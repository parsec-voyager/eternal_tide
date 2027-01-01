"""Build point_line_plane.blend, a map for the Zero Gravity Drone add-on built around auto scale on three, two and one
axes, from eternal_return.blend.

Usage:
    Blender -b eternal_return.blend --python build_point_line_plane.py -- <output.blend> [--zones inferno]
        [--fog | --earth]

--zones builds only the listed zones (comma-separated); "terraces" is the original Inferno, a funnel of terraces,
which is only built when asked for. The Inferno alone (inferno.blend) follows the drone everywhere,
since no other zone is in view. --fog gives the Inferno an EEVEE look with fog, for the Rendered viewport (see
set_fog_look); --earth makes that fog as clear as Earth's air, 23 km visibility at scale 1, with a 50 km clip end.
An Inferno without a biggest level is a surface map instead: build_surface_map.py --mesh plane --factor 3.

Auto scale keeps the drone's scale proportional to its distance from the selected object's origin. With Split Axes,
only the chosen axes count, so the distance is to a point (three axes), a line (two) or a plane (one). Each zone is
built around one of them:

- Gyre (point, loop): a course of gates at odd angles, spiraling in toward a point through nested gyroscope bands.
  Each turn of the course is GYRE_LOOP_FACTOR times smaller than the one outside it, so the world looks the same after
  the loop jump, like the Maelstrom's. Built as one mesh holding a single turn, with linked copies scaled by powers of
  GYRE_LOOP_FACTOR.
- Habitat (line, loop): nested O'Neill cylinders around one axis, each half the radius of the one around it, endless
  inward and along the axis, 2.4 km long. Their hulls are open diagrids you can fly through from any angle, with cities
  hanging toward the axis. Scale only follows the distance to the axis, so flying along it never changes, and every
  habitat looks the same size from inside it. Every period of every level is the same, so the loop (which doubles the
  drone's distance along the axis too) and the wrap along it are seamless wherever you dive toward the axis. Each level
  in has twice as many periods, so the smaller levels are each a patch of periods around the drone that follows it,
  driven by drivers. The habitat spins about its axis (Habitat empty's spin_rpm).
- Inferno (plane, loop): an endless hypostyle hall of horseshoe arches on one flat floor. Scale only follows the height
  above the floor. Each level's arcades run along a square grid of cells a third the size of the level above, centered
  on the hall's center, so each arch stands over three smaller ones and the floor is the same at every scale: the loop
  (x3, with wrap) is seamless wherever you dive, and climbing loops, which pull you toward the center, lead into open
  space, the middle of a cell at every scale. Each level down has 9 times as many cells, so each level is a patch of
  cells around the drone that follows it, driven by drivers, rather than covering the whole wrap range. The clip end
  (50 km at scale 1) hides nothing, so with --fog, arches and pillars keep their width until they're lost in the fog
  (without it, the clip end); a level shows while any of it is within reach. Floor inlays can't fade into the fog,
  since the floor is just below the drone, so they shrink away from 3 to 27 times the drone's height.

The patches move, and the add-on loops and wraps about the clicked object's origin, so each one has a scaling_target
custom property: clicking it selects the zone's empty at its center, which holds the config, instead. They follow the
drone (the Habitat's along its whole axis, the Inferno's throughout its region), so the zones look the same wherever you
click in. The habitat's tubes only reach as far as the camera's clip end.

The zones aren't self-similar about each other's centers, so one in view of another jumps on its loops. They're 7 km
apart, which was out of sight with a clip end of 64; with the user's 10 km (now 50 km), they see each other, so the
Inferno is built alone too.

The scaling configs are written as extensionless JSON files next to the .blend and loaded as Text datablocks whose
filepath points to them (relative to the .blend), like in maelstrom.blend.

Colors are a face-corner color attribute ("Col"), shown by the viewport's Solid shading with Color set to Attribute.
The Gyre's and Inferno's colors repeat with their geometry, so loops don't change them. Every face is wound so its
normal points out of the part it belongs to, which the MatCap needs to shade it right.
"""
import bpy
import colorsys
import math
import os
import random
import re
import sys

import numpy as np
from mathutils import Euler, Matrix, Vector
from mathutils.kdtree import KDTree

HERE = os.path.dirname(os.path.realpath(__file__))     # tools/map_builds, through a link to this script too
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path[:0] = [HERE, os.path.join(REPO, "tools")]

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUTPUT_PATH = os.path.abspath(ARGS[0])
OUTPUT_DIR = os.path.dirname(OUTPUT_PATH)
MAP_NAME = os.path.splitext(os.path.basename(OUTPUT_PATH))[0]
# An option that isn't one (mistyped, or gone: --endless) stops the build, or another map would take the file's place
OPTIONS = ("--zones", "--fog", "--earth", "--overwrite-map-changes")
if unknown := [arg for arg in ARGS[1:] if arg.startswith("--") and arg not in OPTIONS]:
    sys.exit(f"No such option: {', '.join(unknown)} (this script's: {', '.join(OPTIONS)})")
# --zones gyre,habitat,inferno (the default) or a subset
ZONES = ARGS[ARGS.index("--zones") + 1].split(",") if "--zones" in ARGS else ["gyre", "habitat", "inferno"]
# --fog: the blue aerial-perspective fog (see set_fog_look), for the Rendered viewport. --earth: the same fog as clear as
# Earth's air, which you see 23 km through at scale 1 (fog_look.EARTH_VISIBILITY)
EARTH = "--earth" in ARGS
FOG = "--fog" in ARGS or EARTH
FOG_DISTANCE = 23000.0 if EARTH else 60.0      # the fog distance the map is built for, at scale 1
# The drone camera's clip at scale 1, the add-on's: the user's Default Clip Start (0.5 m since 2026-10-29, 0.1 before)
# and 100,000 times that, 50 km. Earth's air still shows 10-30% of things 10 km away; at 50 km they're gone, so with
# --earth the fog ends the view rather than a hard edge.
CLIP_START = 0.5
CLIP_END = 100000 * CLIP_START

# Each config's scale range is a little wider than its loop factor. With a range of exactly 1 / factor to 1, a loop
# lands the drone's scale right on the range's other end, and flying level from there, the smallest wobble looped it
# straight back: the flight harness saw 90 loops in 12 s along the Habitat's axis. Seamless, but the whole map
# re-evaluated every tick.
LOOP_MARGIN = 0.98

# Gyre
GYRE_LOOP_FACTOR = 4.0             # how much smaller each turn of the course is than the one outside it
GYRE_BAND = 10.0                   # r where turn 0 starts. Turn 0 spans 10 to 40.
GYRE_TURNS = range(-9, 4)          # turns -9 (r ~0.00004) to 3 (r up to 2560)
GYRE_CENTER = Vector((0.0, 0.0, 0.0))
SEAM_A, SEAM_B = 0.72, 0.28        # the course's direction from the center follows a tennis ball seam, once a turn
SEAM_ROTATION_DEG = (23.0, -37.0, 61.0)
DIVE_WOBBLE = 0.55                 # the course dives up to this much faster and slower than average, twice a turn
# Gate courses corkscrewing in toward the center from odd directions, so diving at the center at speed, the rings come
# at you nearly face on (the user's way to fly it)
GYRE_ARMS = 6
ARM_CONE_DEG = (10.0, 15.0)        # each corkscrews around its direction at this angle from the center, once a turn
GATE_SPACING = 0.3                 # along a course, as a fraction of r
GATE_OPENING = 0.095               # gate inradius, as a fraction of r
GATE_TOWARD_CENTER = 0.5           # how far each gate's axis is turned from its course toward the center
GATE_TILT_MAX = math.radians(15)   # a random tilt on top of that
ARMILLARY_RADIUS = 2.0             # one set of gyroscope bands per turn, halfway through it (it spans r = 1 to 4)
ARMILLARY_BANDS = 3
ARMILLARY_HALF_WIDTH = 0.1
ARMILLARY_HALF_THICKNESS = 0.012
DEBRIS_PER_TURN = 110

# Habitat: nested O'Neill cylinders around one axis, endless inward and along it. Level k's hull radius is
# HABITAT_RADIUS / 2^k, and each level is built in its own units, where the hull's radius is 1 and its period (what
# everything on it repeats over) is 2.
HABITAT_LOOP_FACTOR = 2.0
HABITAT_RADIUS = 200.0             # level 0's hull radius
HABITAT_LEVELS = range(-1, 21)     # radius 400 m down to 0.2 mm
HABITAT_WRAP = HABITAT_RADIUS * HABITAT_LOOP_FACTOR ** -HABITAT_LEVELS.start   # wrap range +-400 m: the biggest period
HABITAT_LENGTH = 1200.0            # half the habitat's length. Holding its config, the drone stays within the wrap
                                   # range, and at most scale 1, the camera reaches 154 m, so it never sees the ends.
HABITAT_CENTER = Vector((0.0, 0.0, 0.0)) if ZONES == ["habitat"] else Vector((0.0, 7000.0, 600.0))
HABITAT_ROTATION_DEG = (0.0, -22.0, 38.0)   # the habitat's axis is its local X
HABITAT_SPIN_RPM = 0.5
HABITAT_PATCH = 12                 # periods each side of the drone the smaller levels show
HABITAT_DETAIL_IN = 32             # a level shows while the drone is at most this many of its radii from the axis
HABITAT_DETAIL_OUT = 16            # and at least 1/16 of one
LATTICE_ROWS = 4                   # diagrid joint rows per period
LATTICE_AROUND = 12                # joints around each row
LATTICE_BEAM = 0.009               # half width of the diagrid's beams
HELIX_RADIUS = 0.7
HELIX_ANGLE = 0.0                  # where the helix is at x = 0
HELIX_GATES_PER_TURN = 8           # the helix turns once per period
HELIX_GATE_OPENING = 0.07
HELIX_TILT_MAX = math.radians(32)

# Inferno: an endless hypostyle hall on one flat floor, the absolute floor auto scale measures height above. Level k's
# arcades run along a square grid with cells INFERNO_CELL / 3^k across, centered on the hall's center: cell (0, 0) of
# every level is centered there. Each cell splits into 3 x 3 cells of the next level, so every grid line is a line of
# all the finer levels too, and each arch stands over three third-size arches. A loop scales the drone about the center
# by 3, which turns each level into the next. Climbing loops pull the drone toward the center, which is the middle of a
# cell at every scale, so open space all the way up. (In the 2 x 2 version, the center was a corner of every level, and
# climbing ended inside all their pillars.)
INFERNO_LOOP_FACTOR = 3.0
INFERNO_CELL = 9.0                 # level 0's cell, the span of its arches
# Cells of 6561 m (19,683 m with --earth, whose view reaches 38 km) down to 0.46 mm
INFERNO_LEVELS = range(-7, 10) if EARTH else range(-6, 10)
INFERNO_BIGGEST = INFERNO_CELL * INFERNO_LOOP_FACTOR ** -INFERNO_LEVELS.start
INFERNO_WRAP = INFERNO_BIGGEST     # wrap range +-6561 m: two of the biggest cells, which the colors repeat over
# Built alone, nothing else is within the clip end, so the hall follows the drone everywhere. Among the other
# zones, it stays within a region around its center, clear of the Gyre.
INFERNO_ALONE = ZONES == ["inferno"]
INFERNO_CENTER = Vector((0.0, 0.0, 0.0)) if INFERNO_ALONE else Vector((0.0, -7000.0, -400.0))
INFERNO_REGION = 1e6 if INFERNO_ALONE else 3500.0
# Each level's arches and pillars are a patch of cells around the drone (see add_patch_drivers), in the smallest of
# three sizes that still reaches as far as you can see at that level: radius 14 cells, radius 8, and a 5 x 5 block. A
# patch reaches INFERNO_PATCH_COVER cells past the drone in every direction, allowing for where it snaps to. Floor
# inlays and their faders always use the radius-14 patch; past it, a level's pillars would be under 3 pixels wide.
INFERNO_PATCH = 14
INFERNO_PATCHES = ((INFERNO_PATCH, False, ""), (8, False, ".far"), (2, True, ".giant"))  # radius, square, name suffix
INFERNO_PATCH_COVER = (12.0, 6.0, 1.5)
INFERNO_FINE = 32                  # a level shows while its cells are at least 1/32 of the drone's height: smaller,
                                   # its pillars are about a pixel thin
# Arches and pillars keep their width, and show while any of them is within reach, so you can shrink into a column
# until it's lost in the fog. The reach: with --fog, FOG_REACH fog distances (the fog's blue fades to 1% at 8.3; with
# --earth, red, the slowest, at 1.61 visibilities); without, the clip end, a plane, which the 10 mm lens's frame corners
# see CLIP_REACH times as far as.
FOG_REACH = 1.65 if EARTH else 8.5
CLIP_REACH = 2.35
# With --earth, the biggest level's columns are in view at most loops, and there's no bigger level for a diving loop to
# turn them into. So they turn see-through as the drone shrinks (Fog_look_dissolve): solid down to scale 1 / 1.03, gone
# at 1 / 2.97, just before a diving loop at 0.98 / 3 would turn them into the missing level. The level below never
# looks bigger than at scale 1 / 1.02, so it stays solid, and both kinds of loop stay seamless. It goes by the drone's
# scale, not the fog distance, so changing fog_distance keeps the loops seamless.
INFERNO_DISSOLVE = (1.03, 2.97)
# The biggest level has no bigger level for a loop to turn it into, so a diving loop within reach of one of its columns
# jumps. At 6561 m and the default fog, that's about 1.5% of the hall (where the drone could be when a loop happens);
# thinner fog makes it more. The floor inlays can't fade into the fog, since the floor is always just below the drone,
# so they shrink away while their cells grow from 3 to 27 times the drone's height (see add_inlay_faders).
INFERNO_INLAY_FADE = (3.0, 3.0 * INFERNO_LOOP_FACTOR ** 2)
# The floor alone: tiles 256 m across, 33 km in all, beyond the clip end. With --earth, 82 km, past the 38 km you can
# see, its tiles growing toward the edges (see floor_lines).
INFERNO_FLOOR_TILE, INFERNO_FLOOR_TILES = 256.0, 128
INFERNO_FLOOR_SIZE = 41000.0 if EARTH else INFERNO_FLOOR_TILE * INFERNO_FLOOR_TILES / 2
# Where the drone starts, and a point it looks at, from the hall's center
START_AT, START_LOOK = Vector((2.0, 0.7, 4.5)), Vector((40.0, 4.0, 4.0))
# The original Inferno, a funnel of terraces (see build_terraces)
TERRACES_LOOP_FACTOR = 2.0
TERRACES_BAY = 8.0                 # level 0's bay size. It spans heights 8 to 16 above the apex.
TERRACES_LEVELS = range(-6, 15)    # level -6 is 1 km tall, level 14 is half a millimeter
TERRACES_CENTER = Vector((0.0, 0.0, 0.0)) if ZONES == ["terraces"] else Vector((0.0, -14000.0, -400.0))  # the apex
TERRACE_SPRING = 1.45              # where its arches start
TERRACE_APEX = 1.92                # where its arches and vault ribs peak
SPRING = 0.52                      # where the arches start, in cells
ARCH_APEX = 0.98                   # where they peak. A third of that is under SPRING, so the three arches beneath clear
                                   # it.

# --- Colors and mesh building -------------------------------------------------------------------------------------

def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def hsv(h, s, v, a=1.0):
    """An sRGB HSV color as linear RGBA, which is what color attributes store."""
    r, g, b = colorsys.hsv_to_rgb(h % 1.0, s, v)
    return (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), a)


def hsv_array(h, s, v):
    """hsv() for arrays of hues, saturations and values, as an (n, 4) array."""
    h, s, v = np.broadcast_arrays(np.asarray(h, dtype=float) % 1.0, np.asarray(s, dtype=float),
                                  np.asarray(v, dtype=float))
    i = np.floor(h * 6).astype(int) % 6
    f = h * 6 - np.floor(h * 6)
    p, q, t = v * (1 - s), v * (1 - s * f), v * (1 - s * (1 - f))
    rgb = np.stack([np.choose(i, [v, q, p, p, t, v]), np.choose(i, [t, v, v, q, p, p]),
                    np.choose(i, [p, p, t, v, v, q])], axis=-1)
    linear = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    return np.concatenate([linear, np.ones(linear.shape[:-1] + (1,))], axis=-1).astype(np.float32)


class MeshBuilder:
    """Collects parts (vertices, faces and one color per face) into one mesh with a face-corner color attribute.
    Parts are numpy arrays, since the habitat has half a million faces."""

    def __init__(self):
        self.verts = []
        self.faces = []
        self.colors = []
        self.count = 0

    def add(self, verts, faces, colors):
        verts = np.asarray(verts, dtype=np.float64).reshape(-1, 3)
        faces = np.asarray(faces, dtype=np.int64)
        colors = np.asarray(colors, dtype=np.float32)
        if colors.ndim == 1:
            colors = np.broadcast_to(colors, (len(faces), 4))
        self.verts.append(verts)
        self.faces.append(faces + self.count)
        self.colors.append(colors)
        self.count += len(verts)

    def face_count(self):
        return sum(len(f) for f in self.faces)

    def to_mesh(self, name):
        verts = np.concatenate(self.verts)
        sizes = np.concatenate([np.full(len(f), f.shape[1]) for f in self.faces])
        loops = np.concatenate([f.ravel() for f in self.faces])

        mesh = bpy.data.meshes.new(name)
        mesh.vertices.add(len(verts))
        mesh.vertices.foreach_set("co", verts.astype(np.float32).ravel())
        mesh.loops.add(len(loops))
        mesh.loops.foreach_set("vertex_index", loops.astype(np.int32))
        mesh.polygons.add(len(sizes))
        mesh.polygons.foreach_set("loop_start", (np.cumsum(sizes) - sizes).astype(np.int32))
        mesh.polygons.foreach_set("loop_total", sizes.astype(np.int32))
        mesh.update(calc_edges=True)
        mesh.validate()
        assert len(mesh.polygons) == len(sizes), f"{name}: validate() removed faces"

        corner_colors = np.repeat(np.concatenate(self.colors), sizes, axis=0)
        attribute = mesh.color_attributes.new("Col", 'FLOAT_COLOR', 'CORNER')
        attribute.data.foreach_set("color", corner_colors.ravel())
        mesh.color_attributes.active_color = attribute
        mesh.color_attributes.render_color_index = 0
        return mesh


def orient(verts, faces, normals):
    """Reverse the faces whose winding makes their normal point away from the given direction (one per face)."""
    corners = verts[faces]
    winding = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 1])
    flip = (winding * normals).sum(axis=1) < 0
    faces = faces.copy()
    faces[flip] = faces[flip][:, ::-1]
    return faces


def signed_volume(verts, faces):
    """Positive when a closed part's faces point outward."""
    corners = verts[faces]
    return sum(np.einsum('ij,ij->i', corners[:, 0], np.cross(corners[:, i], corners[:, i + 1])).sum()
               for i in range(1, faces.shape[1] - 1)) / 6


def instances(verts, faces, matrices, offsets):
    """Copies of one part, each turned and scaled by a 3x3 matrix and then moved by an offset."""
    verts, faces = np.asarray(verts, dtype=float), np.asarray(faces)
    placed = np.einsum('nij,mj->nmi', matrices, verts) + np.asarray(offsets)[:, None, :]
    shifted = faces[None] + (np.arange(len(matrices)) * len(verts))[:, None, None]
    return placed.reshape(-1, 3), shifted.reshape(-1, faces.shape[1])


def frames(directions, ups):
    """Rotations (n, 3, 3) whose Y axis points along each direction and Z axis as close to up as possible."""
    y = directions / np.linalg.norm(directions, axis=1, keepdims=True)
    z = ups - (ups * y).sum(axis=1, keepdims=True) * y
    z /= np.linalg.norm(z, axis=1, keepdims=True)
    return np.stack([np.cross(y, z), y, z], axis=2)


def y_rotations(angles):
    c, s = np.cos(angles), np.sin(angles)
    zero, one = np.zeros_like(angles), np.ones_like(angles)
    return np.stack([np.stack([c, zero, s], -1), np.stack([zero, one, zero], -1), np.stack([-s, zero, c], -1)], 1)


def cylindrical(x, rho, theta):
    """Points around the X axis, at angle theta from Y toward Z."""
    x, rho, theta = np.broadcast_arrays(x, rho, theta)
    return np.stack([x, rho * np.cos(theta), rho * np.sin(theta)], axis=-1)


# --- Parts --------------------------------------------------------------------------------------------------------

def box(half, drop_bottom=False):
    """A box around the origin, with faces in the order +X, -X, +Y, -Y, +Z, -Z. drop_bottom leaves out -Z."""
    a, b, c = half
    verts = np.array([(sx * a, sy * b, sz * c) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)])
    faces = np.array([(4, 6, 7, 5), (0, 1, 3, 2), (2, 3, 7, 6), (0, 4, 5, 1), (1, 5, 7, 3), (0, 2, 6, 4)])
    return verts, faces[:5] if drop_bottom else faces


def convex(verts, faces):
    """Faces of a convex part around the origin, wound outward."""
    verts, faces = np.asarray(verts, dtype=float), np.asarray(faces)
    return verts, orient(verts, faces, verts[faces].mean(axis=1))


def octahedron(r):
    return convex([(r, 0, 0), (-r, 0, 0), (0, r, 0), (0, -r, 0), (0, 0, r), (0, 0, -r)],
                  [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)])


def tetrahedron(r):
    return convex([(r, r, r), (r, -r, -r), (-r, r, -r), (-r, -r, r)], [(0, 1, 2), (0, 3, 1), (0, 2, 3), (1, 3, 2)])


def polygon_ring(sides, inradius, width, depth, angle=0.0):
    """A gate: a regular polygon frame around the Y axis, with an opening of the given inradius."""
    corner = 1 / math.cos(math.pi / sides)
    verts = []
    for i in range(sides):
        a = angle + 2 * math.pi * i / sides
        for r in ((inradius + width) * corner, inradius * corner):
            for y in (-depth / 2, depth / 2):
                verts.append((r * math.cos(a), y, r * math.sin(a)))
    faces = []
    for i in range(sides):
        a, b = 4 * i, 4 * ((i + 1) % sides)
        faces += [(a, a + 1, b + 1, b), (a + 2, b + 2, b + 3, a + 3), (a + 1, a + 3, b + 3, b + 1), (a, b, b + 2, a + 2)]
    return np.array(verts), np.array(faces)


def tube(points, ups, half_side, half_up, closed, caps=True):
    """A tube with a rectangular cross-section along a polyline: half_up along ups, half_side across them."""
    points, ups = np.asarray(points, dtype=float), np.broadcast_to(np.asarray(ups, dtype=float), np.shape(points))
    n = len(points)
    if closed:
        tangents = np.roll(points, -1, axis=0) - np.roll(points, 1, axis=0)
    else:
        tangents = np.gradient(points, axis=0)
    rotation = frames(tangents, ups)
    side, up = rotation[:, :, 0], rotation[:, :, 2]   # side is tangent x up
    corners = [(1, 1), (-1, 1), (-1, -1), (1, -1)]
    verts = np.stack([points + sx * half_side * side + su * half_up * up for sx, su in corners], axis=1).reshape(-1, 3)
    faces = []
    for k in range(n if closed else n - 1):
        a, b = 4 * k, 4 * ((k + 1) % n)
        faces += [(a + c, b + c, b + (c + 1) % 4, a + (c + 1) % 4) for c in range(4)]
    if not closed and caps:
        faces += [(0, 1, 2, 3), (4 * n - 1, 4 * n - 2, 4 * n - 3, 4 * n - 4)]
    return verts, np.array(faces)


def check_parts():
    """Every part's faces point outward."""
    parts = {
        "box": box((1, 2, 3)),
        "octahedron": octahedron(1),
        "tetrahedron": tetrahedron(1),
        "polygon_ring": polygon_ring(5, 1, 0.2, 0.3),
        "tube": tube([(0, 0, 0), (1, 0.2, 0), (2, 0, 0.3)], (0, 0, 1), 0.1, 0.2, closed=False),
        "closed tube": tube([(math.cos(a), math.sin(a), 0) for a in np.linspace(0, 6.2, 40)], (0, 0, 1), 0.1, 0.05,
                            closed=True),
    }
    for name, (verts, faces) in parts.items():
        assert signed_volume(verts, faces) > 0, f"{name} faces point inward"


def gate_tilts(count, tilt_max):
    """Odd angles for a course's gates: how far each gate's axis tilts from the course, and which way. Each gate leans
    the golden angle around the course from the last one, so neighbors never lean the same way. Every fifth gate is
    straight on, as a breather."""
    i = np.arange(count)
    tilt = tilt_max * (0.35 + 0.65 * ((i * 0.618034 + 0.2) % 1.0))
    tilt[i % 5 == 0] = 0.0
    return tilt, np.radians(137.508) * i


STAR = 88                          # an 8-point star gate: two square frames, one turned 45 degrees


def gate_frame(sides):
    """A gate's frame around an opening of inradius 1, as (verts, faces), and its outer corners, for nubs. STAR is two
    squares, the second a little thinner so their faces aren't flush where they cross, around an octagonal opening."""
    if sides == STAR:
        first = polygon_ring(4, 1.0, 0.22, 0.2)
        second = polygon_ring(4, 1.0, 0.22, 0.18, math.pi / 4)
        verts, faces = np.concatenate([first[0], second[0]]), np.concatenate([first[1], second[1] + len(first[0])])
        corners, radius = 8, 1.22 / math.cos(math.pi / 4)
    else:
        verts, faces = polygon_ring(sides, 1.0, 0.22, 0.2)
        corners, radius = sides, 1.22 / math.cos(math.pi / sides)
    angles = 2 * math.pi * np.arange(corners) / corners
    return verts, faces, np.stack([radius * np.cos(angles), 0 * angles, radius * np.sin(angles)], axis=1)


def add_gates(builder, centers, tangents, ups, inradii, sides, tilt_max, colors, nub_color=None):
    """Gates along a course, each a polygon frame of the given number of sides around a tilted axis. With a nub_color,
    polygons get a nub on each corner, like the Maelstrom's gates."""
    count = len(centers)
    tangents = tangents / np.linalg.norm(tangents, axis=1, keepdims=True)
    ups = ups - (ups * tangents).sum(axis=1, keepdims=True) * tangents
    ups /= np.linalg.norm(ups, axis=1, keepdims=True)
    across = np.cross(tangents, ups)

    tilt, lean = gate_tilts(count, tilt_max)
    axes = np.cos(lean)[:, None] * ups + np.sin(lean)[:, None] * across
    normals = tangents * np.cos(tilt)[:, None] + np.cross(axes, tangents) * np.sin(tilt)[:, None]
    rolls = np.arange(count) * 0.83
    matrices = frames(normals, ups) @ y_rotations(rolls) * inradii[:, None, None]

    sides = np.asarray(sides)
    for n in np.unique(sides):
        chosen = sides == n
        verts, faces, corners = gate_frame(int(n))
        placed_verts, placed_faces = instances(verts, faces, matrices[chosen], centers[chosen])
        builder.add(placed_verts, placed_faces, np.repeat(colors[chosen], len(faces), axis=0))
        if nub_color and len(corners) <= 8:
            nub_verts, nub_faces = octahedron(0.13)
            corner_offsets = np.einsum('nij,mj->nmi', matrices[chosen], corners) + centers[chosen][:, None]
            nub_matrices = np.repeat(matrices[chosen], len(corners), axis=0)
            builder.add(*instances(nub_verts, nub_faces, nub_matrices, corner_offsets.reshape(-1, 3)), nub_color)


def shape_sequence(count, seed, shapes=(3, 4, 5, 6, 8, 24, STAR)):
    """Gate shapes as numbers of sides (24 for round, or STAR), never the same twice in a row"""
    rng = random.Random(seed)
    sides = []
    for _ in range(count):
        sides.append(rng.choice([n for n in shapes if not sides or n != sides[-1]]))
    return sides


# --- Gyre ---------------------------------------------------------------------------------------------------------

SEAM_MATRIX = np.array(Euler([math.radians(a) for a in SEAM_ROTATION_DEG]).to_matrix())
SEAM_C = 2 * math.sqrt(SEAM_A * SEAM_B)


def gyre_arms():
    """The courses: (direction, two axes across it, cone angle, handedness, phase). The directions are spread evenly
    (a Fibonacci sphere) and turned to odd angles, so whichever way you come in from, one is near."""
    rng = np.random.default_rng(11)
    golden = math.pi * (3 - math.sqrt(5))
    arms = []
    for i in range(GYRE_ARMS):
        z = 1 - 2 * (i + 0.5) / GYRE_ARMS
        direction = SEAM_MATRIX @ np.array((math.sqrt(1 - z * z) * math.cos(golden * i),
                                            math.sqrt(1 - z * z) * math.sin(golden * i), z))
        across = np.cross(direction, (0.0, 0.0, 1.0) if abs(direction[2]) < 0.9 else (1.0, 0.0, 0.0))
        across /= np.linalg.norm(across)
        cone = math.radians(ARM_CONE_DEG[0] + (ARM_CONE_DEG[1] - ARM_CONE_DEG[0]) * rng.random())
        arms.append((direction, across, np.cross(direction, across), cone, 1 if i % 2 else -1,
                     rng.uniform(0, 2 * math.pi)))
    return arms


def arm_points(arm, t):
    """Points on one course, in turn 0's units. t from 0 to 1 is one turn, from r = 4 in to r = 1, corkscrewing once
    around the course's direction. Every turn repeats the last at a quarter the size, so arm_points(arm, t + 1) =
    arm_points(arm, t) / 4: loops land on the same view."""
    direction, e1, e2, cone, handed, phase = arm
    t = np.atleast_1d(np.asarray(t, dtype=float))
    # The dive speeds up and slows down twice a turn
    depth = t + DIVE_WOBBLE * np.sin(4 * math.pi * t) / (4 * math.pi)
    angle = handed * 2 * math.pi * t + phase
    pointing = (math.cos(cone) * direction[None]
                + math.sin(cone) * (np.cos(angle)[:, None] * e1[None] + np.sin(angle)[:, None] * e2[None]))
    return (GYRE_LOOP_FACTOR ** (1 - depth))[:, None] * pointing


def arm_gate_parameters(arm):
    """t of each gate in a turn, evenly spaced by distance along the course in units of r, which is how the drone
    sees it with auto scale."""
    t = np.linspace(0.0, 1.0, 20001)
    points = arm_points(arm, t)
    steps = np.linalg.norm(np.diff(points, axis=0), axis=1) / np.linalg.norm(points[1:] + points[:-1], axis=1) * 2
    arc = np.concatenate([[0.0], np.cumsum(steps)])
    count = round(arc[-1] / GATE_SPACING)
    return np.interp((np.arange(count) + 0.5) * arc[-1] / count, arc, t), arc[-1]


def gyre_course(t):
    """Every course's points for the same t, together"""
    return np.concatenate([arm_points(arm, t) for arm in gyre_arms()])


def great_circle(normal, radius, count):
    """Points around a circle about the origin, across normal"""
    e1 = np.cross(normal, (0.0, 0.0, 1.0) if abs(normal[2]) < 0.9 else (1.0, 0.0, 0.0))
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(normal, e1)
    a = 2 * math.pi * np.arange(count) / count
    return radius * (np.cos(a)[:, None] * e1 + np.sin(a)[:, None] * e2)


def choose_armillary(course_tree, gate_tree):
    """Normals for the gyroscope bands: at odd angles to each other, and as far from the course and the gates as
    possible. Every turn has the same bands, so the course crosses them once a turn."""
    best = None
    for seed in range(300):
        rng = np.random.default_rng(seed)
        normals = rng.normal(size=(ARMILLARY_BANDS, 3))
        normals /= np.linalg.norm(normals, axis=1, keepdims=True)
        dots = np.abs(normals @ normals.T)[np.triu_indices(ARMILLARY_BANDS, 1)]
        if dots.max() > math.cos(math.radians(35)) or dots.min() < math.cos(math.radians(80)):
            continue
        circle = np.concatenate([great_circle(n, ARMILLARY_RADIUS, 256) for n in normals])
        course_clearance = min(course_tree.find(p)[2] for p in circle)
        gate_clearance = min(gate_tree.find(p)[2] for p in circle)
        score = min(course_clearance, 2.5 * gate_clearance)
        if best is None or score > best[0]:
            best = (score, normals, course_clearance, gate_clearance)
    print(f"gyre bands: course clearance {best[2] / ARMILLARY_RADIUS:.3f} r, gate clearance "
          f"{best[3] / ARMILLARY_RADIUS:.3f} r (band half width {ARMILLARY_HALF_WIDTH / ARMILLARY_RADIUS:.3f} r)")
    return best[1]


def kd_tree(points):
    tree = KDTree(len(points))
    for i, p in enumerate(points):
        tree.insert(p, i)
    tree.balance()
    return tree


def build_gyre_turn():
    """One turn of the Gyre, for r from 1 to GYRE_LOOP_FACTOR."""
    builder = MeshBuilder()

    # Gates along each course, their axes turned partway from the course toward the center, so diving at the center
    # you meet them nearly face on, but have to follow the corkscrew to go through them
    total = 0
    for a, arm in enumerate(gyre_arms()):
        gate_t, course_length = arm_gate_parameters(arm)
        count = len(gate_t)
        centers = arm_points(arm, gate_t)
        tangents = arm_points(arm, gate_t + 1e-5) - arm_points(arm, gate_t - 1e-5)
        tangents /= np.linalg.norm(tangents, axis=1, keepdims=True)
        inward = -centers / np.linalg.norm(centers, axis=1, keepdims=True)
        axes = (1 - GATE_TOWARD_CENTER) * tangents + GATE_TOWARD_CENTER * inward
        radii = np.linalg.norm(centers, axis=1)
        inradii = GATE_OPENING * radii * (0.85 + 0.3 * ((np.arange(count) * 0.381966 + 0.5) % 1.0))
        colors = hsv_array(a / GYRE_ARMS + 0.6 * np.arange(count) / count, 0.85, 1.0)
        add_gates(builder, centers, axes, -centers, inradii, shape_sequence(count, 5 + a), GATE_TILT_MAX, colors,
                  hsv(0, 0, 1.0))
        if a == 0:
            # The first gate of one course gets a white halo every turn, so you can count loops
            halo_verts, halo_faces = polygon_ring(40, 1.5, 0.1, 0.1)
            halo_matrix = frames(axes[:1], -centers[:1]) * inradii[0]
            builder.add(*instances(halo_verts, halo_faces, halo_matrix, centers[:1]), hsv(0, 0, 1.0))
        total += count
    print(f"gyre: {GYRE_ARMS} courses, {total} gates per turn")

    # Gyroscope bands, crossing at odd angles, with a bearing where each pair meets
    course = gyre_course(np.linspace(-0.3, 1.3, 1500))
    gate_verts = np.concatenate(builder.verts)
    normals = choose_armillary(kd_tree(course), kd_tree(gate_verts))
    band_hues = (0.11, 0.53, 0.86)
    for normal, hue in zip(normals, band_hues):
        points = great_circle(normal, ARMILLARY_RADIUS, 192)
        verts, faces = tube(points, normal, ARMILLARY_HALF_THICKNESS, ARMILLARY_HALF_WIDTH, closed=True)
        ticks = (np.arange(len(faces)) // 4) % 8 == 0
        builder.add(verts, faces, np.where(ticks[:, None], hsv(hue, 0.25, 1.0), hsv(hue, 0.9, 0.95)))
    for i in range(ARMILLARY_BANDS):
        for j in range(i + 1, ARMILLARY_BANDS):
            direction = np.cross(normals[i], normals[j])
            direction /= np.linalg.norm(direction)
            for sign in (1, -1):
                verts, faces = octahedron(0.16)
                builder.add(verts + sign * ARMILLARY_RADIUS * direction, faces, hsv(0.13, 0.2, 1.0))

    # Debris: tumbling crystals and little rings, kept away from the course and the bands
    rng = np.random.default_rng(3)
    course_all = gyre_course(np.linspace(-1.2, 2.2, 4000))
    course_tree = kd_tree(course_all)
    shapes = [octahedron(1.0), tetrahedron(0.7), box((0.6, 0.6, 0.6)), polygon_ring(6, 0.8, 0.3, 0.3)]
    placed = 0
    while placed < DEBRIS_PER_TURN:
        r = GYRE_LOOP_FACTOR ** rng.random()
        direction = rng.normal(size=3)
        direction /= np.linalg.norm(direction)
        center = r * direction
        if course_tree.find(center)[2] < 0.25 * r:
            continue
        in_plane = center[None] - (normals @ center)[:, None] * normals
        nearest = ARMILLARY_RADIUS * in_plane / np.linalg.norm(in_plane, axis=1, keepdims=True)
        if np.linalg.norm(center[None] - nearest, axis=1).min() < 0.15 * r + ARMILLARY_HALF_WIDTH:
            continue
        rotation = np.array(Matrix.Rotation(rng.uniform(0, 6.3), 3, Vector(rng.normal(size=3)).normalized()))
        verts, faces = shapes[rng.integers(len(shapes))]
        size = r * rng.uniform(0.008, 0.02)
        builder.add(verts @ rotation.T * size + center, faces, hsv(rng.random(), 0.6, 1.0))
        placed += 1

    return builder.to_mesh("Gyre_turn"), builder.face_count()


def check_gyre_clearance(mesh):
    """How close the course comes to anything in the Gyre, as a fraction of r. Through a gate, that's its opening."""
    verts = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    mesh.vertices.foreach_get("co", verts)
    verts = verts.reshape(-1, 3)
    # Turns 1, 0, -1 and -2, which hold the course from t = -1 to 2
    tree = kd_tree(np.concatenate([verts * GYRE_LOOP_FACTOR ** n for n in (1, 0, -1, -2)]))
    t = np.tile(np.linspace(0.0, 1.0, 2000), GYRE_ARMS)
    course = gyre_course(np.linspace(0.0, 1.0, 2000))
    clearance = np.array([tree.find(p)[2] for p in course]) / np.linalg.norm(course, axis=1)
    worst = np.argsort(clearance)[:3]
    print("gyre: course clearance min", ", ".join(f"{clearance[i]:.3f} r at t={t[i]:.3f}" for i in worst))


def build_gyre(collection, config_text):
    mesh, faces = build_gyre_turn()
    check_gyre_clearance(mesh)
    parent = bpy.data.objects.new("Gyre", None)
    parent.location = GYRE_CENTER
    parent.empty_display_size = GYRE_BAND
    collection.objects.link(parent)
    # Off by default, since a turning course is harder to fly. For VJ sets: the whole Gyre turns about the vertical
    # through its center, which loops still land on identically.
    add_spin(parent, 0.0, 2)
    for n in GYRE_TURNS:
        obj = bpy.data.objects.new(f"Gyre{n:+d}", mesh)
        obj.scale = [GYRE_BAND * GYRE_LOOP_FACTOR ** n] * 3
        obj.parent = parent
        obj["scaling_config"] = config_text
        collection.objects.link(obj)
    return faces * len(GYRE_TURNS)


# --- Habitat ------------------------------------------------------------------------------------------------------

def along(angle):
    """Rotation whose X is the habitat's axis, Y goes around it and Z points at it, at the given angle"""
    return np.stack([(1.0, 0.0, 0.0), cylindrical(0, 1, angle + math.pi / 2), -cylindrical(0, 1, angle)], 1)


def merged(builder):
    """A builder's parts as one (verts, quads, colors)"""
    return np.concatenate(builder.verts), np.concatenate(builder.faces), np.concatenate(builder.colors)


GEM = np.array(Matrix.Rotation(math.atan(math.sqrt(2)), 3, 'X') @ Matrix.Rotation(math.pi / 4, 3, 'Z'))


def lattice_node(row, column):
    """Where a diagrid node is, as (x, angle), in a level's own units. Odd rows sit halfway between even rows' nodes."""
    return 2.0 * row / LATTICE_ROWS, 2 * math.pi * (column + 0.5 * (row % 2)) / LATTICE_AROUND


def habitat_period():
    """One period of the habitat, x from 0 to 2 in a level's own units (hull radius 1, the next habitat in at 1/2),
    as (verts, quads, colors). Every period of every level is the same, so a loop (which doubles the drone's distance
    from the axis and along it) and a wrap along it land on an identical view.

    The hull is an open diagrid you can fly through from any angle: two sets of beams spiraling opposite ways, rainbow
    around the habitat, with 8-point star rosettes on the joints. The cities hang from it toward the axis, spires with
    lanterns on their tips, and spokes hang the next habitat in. One turn of the helix gate course runs through it.
    Everything is thin, so where a level's patch ends, its parts are less than a pixel across."""
    rng = np.random.default_rng(100)
    builder = MeshBuilder()

    def beam(p0, p1, half, color, up=None):
        """A straight beam, its sides facing away from the axis unless up says otherwise"""
        if up is None:
            up = ((np.asarray(p0) + np.asarray(p1)) / 2) * (0.0, 1.0, 1.0)
        verts, faces = tube([p0, p1], np.asarray(up) / np.linalg.norm(up), half, half, closed=False, caps=False)
        builder.add(verts, faces, color)

    # Diagrid beams, from each node to the two nearest nodes in the next row: one beam of each spiral
    for row in range(LATTICE_ROWS):
        for column in range(LATTICE_AROUND):
            x0, a0 = lattice_node(row, column)
            for step, family in ((0.5, 0.0), (-0.5, 0.5)):
                x1, a1 = x0 + 2.0 / LATTICE_ROWS, a0 + step * 2 * math.pi / LATTICE_AROUND
                hue = (a0 + a1) / 2 / (2 * math.pi) + family
                beam(cylindrical(x0, 1.0, a0), cylindrical(x1, 1.0, a1), LATTICE_BEAM, hsv(hue, 0.85, 1.0))

    # 8-point star rosettes on the even rows' joints, flat against the hull, gold and white
    outer, inner = 0.035, 0.035 * math.cos(math.pi / 4) / math.cos(math.pi / 8)
    star = [(0.0, 0.0)] + [(r * math.cos(a), r * math.sin(a)) for k in range(8)
                           for r, a in ((outer, k * math.pi / 4), (inner, (k + 0.5) * math.pi / 4))]
    kites = np.array([(0, 16 if k == 0 else 2 * k, 1 + 2 * k, 2 + 2 * k) for k in range(8)])
    kite_colors = [hsv(0.12, 0.7, 1.0) if k % 2 else hsv(0.12, 0.1, 1.0) for k in range(8)]
    for row in range(0, LATTICE_ROWS, 2):
        for column in range(LATTICE_AROUND):
            x, angle = lattice_node(row, column)
            # In the hull's tangent plane: along the axis and around it, just outside the beams, so not flush with them
            verts = np.array([cylindrical(x + u, 1.0 + 1.5 * LATTICE_BEAM, angle) + v * cylindrical(0, 1, angle + math.pi / 2)
                              for u, v in star])
            builder.add(verts, kites, kite_colors)

    # Spokes and cities on the joints in the middle of what were the land strips. Each spoke is where the helix is
    # far across the axis, and ends on a joint of the next habitat in, which has twice the rows.
    for row, column, kind in ((2, 1, "spoke"), (0, 5, "spoke"), (2, 9, "spoke"),
                              (0, 1, "city"), (2, 5, "city"), (0, 9, "city")):
        x, angle = lattice_node(row, column)
        if kind == "spoke":
            beam(cylindrical(x, 1.0, angle), cylindrical(x, 0.5, angle), 0.006, hsv(0.87, 0.6, 1.0), up=(1.0, 0.0, 0.0))
            continue
        # A city: spires hanging toward the axis around the joint, with a glowing lantern on each tip. At most 0.13
        # long, so they stay clear of the helix's gates.
        city_hue = rng.random()
        for k in range(7):
            spread = 0.05 * math.sqrt((k + 0.5) / 7)
            turn = k * 2.39996
            sx, sa = x + spread * math.cos(turn), angle + spread * math.sin(turn)
            length = 0.04 + 0.09 * rng.random()
            half_width = 0.004 + 0.003 * rng.random()
            verts, faces = box((half_width, half_width, length / 2), drop_bottom=True)
            builder.add(verts @ along(sa).T + cylindrical(sx, 1.0 - length / 2, sa), faces,
                        hsv(city_hue + 0.07 * k, 0.6, 0.8))
            # A lantern: a little cube stood on a corner, like a gem
            verts, faces = box((0.008, 0.008, 0.008))
            verts = verts @ GEM.T + cylindrical(sx, 1.0 - length - 0.012, sa)
            builder.add(verts, faces, hsv(city_hue + 0.5 + 0.07 * k, 0.3, 1.0))

    # One turn of the helix gate course. No triangles: their corners reach 2.4 times the opening out, into the cities
    # or the next hull.
    count = HELIX_GATES_PER_TURN
    gate_x = (np.arange(count) + 0.5) * 2 / count
    gate_angles = HELIX_ANGLE + math.pi * gate_x
    centers = cylindrical(gate_x, HELIX_RADIUS, gate_angles)
    tangents = np.concatenate([np.ones((count, 1)),
                               math.pi * HELIX_RADIUS * cylindrical(0, 1, gate_angles + math.pi / 2)[:, 1:]], axis=1)
    inradii = HELIX_GATE_OPENING * (0.85 + 0.3 * ((np.arange(count) * 0.381966 + 0.5) % 1.0))
    colors = hsv_array(0.62 + np.arange(count) / count, 0.85, 1.0)
    add_gates(builder, centers, tangents, -cylindrical(0, 1, gate_angles), inradii,
              shape_sequence(count, 20, shapes=(4, 5, 6, 8, 16, STAR)), HELIX_TILT_MAX, colors)

    return merged(builder)


def tile_periods(period, first, count, name):
    """count copies of the period, starting first periods along X, as one mesh"""
    verts, faces, colors = period
    offsets = 2.0 * np.arange(first, first + count)
    offsets = np.stack([offsets, 0 * offsets, 0 * offsets], axis=1)
    builder = MeshBuilder()
    builder.add(*instances(verts, faces, np.tile(np.eye(3), (count, 1, 1)), offsets), np.tile(colors, (count, 1)))
    return builder.to_mesh(name), builder.face_count()


def check_habitat_clearance(mesh):
    """How close the helix comes to anything, as a fraction of the drone's distance from the axis there, in this
    level and the ones either side of it."""
    verts = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    mesh.vertices.foreach_get("co", verts)
    verts = verts.reshape(-1, 3)
    verts = verts[np.abs(verts[:, 0]) < 8.0]
    tree = kd_tree(np.concatenate([verts * HABITAT_LOOP_FACTOR ** n for n in (1, 0, -1)]))
    x = np.linspace(-2.0, 2.0, 4000)
    path = cylindrical(x, HELIX_RADIUS, HELIX_ANGLE + math.pi * x)
    clearance = np.array([tree.find(p)[2] for p in path]) / HELIX_RADIUS
    print(f"habitat: helix clearance min {clearance.min():.3f} rho")


def add_spin(empty, rpm, axis):
    """Spin an empty about one of its own axes while the timeline plays, which it does while flying, at its spin_rpm
    custom property. rotation_euler X turns about the object's own X axis (Z about the world Z), so that axis stays
    put, and everything parented to the empty turns together, so loops still land on an identical view."""
    empty["spin_rpm"] = rpm
    driver = empty.driver_add("rotation_euler", axis).driver
    driver.type = 'SCRIPTED'
    for name, id_type, target, path in (("rpm", 'OBJECT', empty, '["spin_rpm"]'),
                                        ("fps", 'SCENE', bpy.context.scene, "render.fps")):
        variable = driver.variables.new()
        variable.name = name
        variable.type = 'SINGLE_PROP'
        variable.targets[0].id_type = id_type
        variable.targets[0].id = target
        variable.targets[0].data_path = path
    driver.expression = f"{empty.rotation_euler[axis]!r} + frame / fps * rpm * 2 * pi / 60"
    assert driver.is_simple_expression


# The Inferno's drivers read the drone's location relative to the hall from inferno_tracker, an empty that copies the
# drone camera's location, parented to the Inferno empty. Values several drivers share (the drone's height, and the
# faders' cell sizes) are computed once, as custom properties on inferno_metrics. That also keeps each expression under
# the 255 characters Blender keeps of one.
inferno_tracker = None
inferno_metrics = None


def add_inferno_driver(obj, index, expression, path="location", extra=None):
    """Drive obj's location along one axis (or another property: path, with index None for a single value) by an
    expression of the drone's location in the hall (x, y, z), inferno_metrics's properties, each by its own name, and
    extra variables: name -> (id_type, id, data_path) for a property, or (object, transform_type) for a world-space
    transform. Kept to Blender's simple expressions, which don't need Python scripts allowed to run."""
    driver = (obj.driver_add(path) if index is None else obj.driver_add(path, index)).driver
    driver.type = 'SCRIPTED'
    for name, axis in (("x", 'LOC_X'), ("y", 'LOC_Y'), ("z", 'LOC_Z')):
        variable = driver.variables.new()
        variable.name = name
        variable.type = 'TRANSFORMS'
        variable.targets[0].id = inferno_tracker
        variable.targets[0].transform_type = axis
        variable.targets[0].transform_space = 'LOCAL_SPACE'
    used = lambda name: re.search(rf"\b{name}\b", expression)
    properties = [(name, 'OBJECT', inferno_metrics, f'["{name}"]') for name in inferno_metrics.keys() if used(name)]
    for name, id_type, target, data_path in properties:
        variable = driver.variables.new()
        variable.name = name
        variable.type = 'SINGLE_PROP'
        variable.targets[0].id_type = id_type
        variable.targets[0].id = target
        variable.targets[0].data_path = data_path
    for name, target in (extra or {}).items():
        variable = driver.variables.new()
        variable.name = name
        if len(target) == 3:
            variable.type = 'SINGLE_PROP'
            variable.targets[0].id_type, variable.targets[0].id = target[0], target[1]
            variable.targets[0].data_path = target[2]
        else:
            variable.type = 'TRANSFORMS'
            variable.targets[0].id = target[0]
            variable.targets[0].transform_type, variable.targets[0].transform_space = target[1], 'WORLD_SPACE'
    # Blender keeps only the first 255 characters of an expression
    assert len(expression) < 256, expression
    driver.expression = expression
    assert driver.is_simple_expression, expression


def num(value, digits=None):
    """A number for an expression: exact by default, or rounded to that many significant digits. Never like 2.9e-05,
    which is how repr() writes the smallest levels' sizes and which simple expressions can't read."""
    if digits is None:
        return np.format_float_positional(float(value), trim='0')
    return np.format_float_positional(float(value), precision=digits, unique=False, fractional=False, trim='0')


def add_inferno_metric(name, expression, extra=None):
    """A custom property on inferno_metrics, driven by an expression of x, y, z and extra variables only (see
    add_inferno_driver), never of other metrics, so it never waits on another of the same object's drivers."""
    inferno_metrics[name] = 0.0
    add_inferno_driver(inferno_metrics, None, expression, path=f'["{name}"]', extra=extra)


def add_habitat_drivers(obj, radius, follows, tracker):
    """Hide a level, by moving it far off, while its radius is too big or too small for the drone to see. If it
    follows the drone, keep it centered on the drone along the axis, snapped to whole periods, which is what
    everything repeats over, so moving it never changes what's there. A loop doubles the drone's distance from the axis
    and along it, so the next level out then lands exactly where this one was, and a wrap moves the drone a whole
    number of periods. Each level in has twice as many periods, so without patches, the small levels would have to
    fill the whole habitat.

    A patch follows the drone only as far as keeps it inside the habitat's length, so the habitat ends there. Within
    the length, every level reaches every point, so wherever you click in, the first wrap is seamless.

    tracker copies the drone camera's location, parented to the habitat, so its local location is the drone's along
    the habitat's axis (X) and around it."""
    distance = "sqrt(y * y + z * z)"
    hidden = f"({distance} > {HABITAT_DETAIL_IN * radius!r}) + ({distance} < {radius / HABITAT_DETAIL_OUT!r})"
    expressions = [(1, f"-10000000.0 * ({hidden})")]
    if follows:
        period = 2 * radius
        limit = HABITAT_LENGTH - 2 * HABITAT_PATCH * radius
        expressions.append((0, f"floor(min(max(x, {-limit!r}), {limit!r}) / {period!r} + 0.5) * {period!r}"))
    for index, expression in expressions:
        driver = obj.driver_add("location", index).driver
        driver.type = 'SCRIPTED'
        for name, axis in (("x", 'LOC_X'), ("y", 'LOC_Y'), ("z", 'LOC_Z')):
            variable = driver.variables.new()
            variable.name = name
            variable.type = 'TRANSFORMS'
            variable.targets[0].id = tracker
            variable.targets[0].transform_type = axis
            variable.targets[0].transform_space = 'LOCAL_SPACE'
        driver.expression = expression
        assert driver.is_simple_expression, expression


def build_habitat(collection, config_text):
    """The Habitat empty holds the config and sits at the center, so loops and wraps happen about it. The levels move,
    so clicking one selects the empty instead (the add-on's scaling_target).

    The biggest levels have few periods in the habitat's length, so they're whole, fixed meshes. The rest are a patch
    of 2 * HABITAT_PATCH periods that follows the drone."""
    parent = bpy.data.objects.new("Habitat", None)
    parent.location = HABITAT_CENTER
    parent.rotation_euler = [math.radians(a) for a in HABITAT_ROTATION_DEG]
    parent.empty_display_size = HABITAT_RADIUS
    parent["scaling_config"] = config_text
    collection.objects.link(parent)
    add_spin(parent, HABITAT_SPIN_RPM, 0)

    # Where the drone is relative to the habitat, for the levels' drivers. One expression working it out from world
    # locations was too long for Blender's simple expressions.
    tracker = bpy.data.objects.new("Habitat_drone", None)
    tracker.parent = parent
    tracker.constraints.new('COPY_LOCATION').target = bpy.data.objects["Drone_Camera"]
    tracker.empty_display_size = 1.0
    collection.objects.link(tracker)

    period = habitat_period()
    patch_mesh, patch_faces = tile_periods(period, -HABITAT_PATCH, 2 * HABITAT_PATCH, "Habitat_patch")
    check_habitat_clearance(patch_mesh)
    shown = 0
    for k in HABITAT_LEVELS:
        radius = HABITAT_RADIUS * HABITAT_LOOP_FACTOR ** -k
        follows = 2 * HABITAT_PATCH * radius < HABITAT_LENGTH / 2
        if follows:
            mesh, faces = patch_mesh, patch_faces
        else:
            periods = math.ceil(HABITAT_LENGTH / (2 * radius))
            mesh, faces = tile_periods(period, -periods, 2 * periods, f"Habitat{k:+d}")
        obj = bpy.data.objects.new(f"Habitat{k:+d}", mesh)
        obj.scale = [radius] * 3
        obj.parent = parent
        obj["scaling_target"] = parent
        collection.objects.link(obj)
        add_habitat_drivers(obj, radius, follows, tracker)
        shown = max(shown, faces)
    # Levels from 1/32 to 16 times the drone's distance from the axis show: about 10 at once
    return 10 * patch_faces


# --- Inferno ------------------------------------------------------------------------------------------------------

PILLAR_COLOR = hsv(0.12, 0.2, 1.0)     # the pillars below the capitals, every level's
FLOOR_COLOR = hsv(0.72, 0.6, 0.08)
# The parts that can be within reach, in cells (see inferno_in_reach): pillars on the corners within "pillar" of them, up
# to "pillar_top"; arches along the grid lines within "arch" of them, from "arch_low" to "arch_high" up
STRUCTURE = {"pillar": 0.035, "pillar_top": 0.55, "arch": 0.03, "arch_low": 0.41, "arch_high": 1.01}


def pointed_arch(segments_per_side):
    """A horseshoe-pointed arch of span 1 along X, springing at SPRING and peaking at ARCH_APEX: two circular arcs
    centered on the springing line, each starting a little below it and curling in, like the Moorish arches of the
    Great Mosque of Cordoba."""
    rise = ARCH_APEX - SPRING
    radius = 0.25 + rise ** 2          # so each arc, centered this far in from its end, meets the other at the apex
    peak = math.acos((radius - 0.5) / radius)
    angles = np.linspace(-0.18, peak, segments_per_side + 1)
    left = np.stack([radius - radius * np.cos(angles), 0 * angles, SPRING + radius * np.sin(angles)], axis=1)
    right = left[::-1][1:] * (-1, 1, 1) + (1, 0, 0)
    return np.concatenate([left, right])


def combine(parts):
    """One (verts, faces, colors[, extra per vertex]) from a list of them."""
    verts, faces, colors, extras, count = [], [], [], [], 0
    for part in parts:
        v, f, c = part[:3]
        verts.append(np.asarray(v, dtype=float))
        faces.append(np.asarray(f) + count)
        colors.append(np.asarray(c, dtype=np.float32).reshape(-1, 4))
        if len(part) > 3:
            extras.append(np.asarray(part[3], dtype=float))
        count += len(v)
    combined = (np.concatenate(verts), np.concatenate(faces), np.concatenate(colors))
    return combined + (np.concatenate(extras),) if extras else combined


def build_inferno_cell():
    """The parts of one grid cell, [0, 1] x [0, 1] at the cell's level, in the four color variants a 2 x 2 block of
    cells cycles through: (arches, inlays) per variant, each (verts, faces, colors, collapse), where collapse is the
    point each vertex shrinks toward as a fader fades it out (see add_inlay_faders): the inlay's center, or for the
    arches (which no longer fade) the pillar's axis and the arch's center line. The floor inlays are separate from the
    arches (with the pillar), since they leave the view differently."""
    variants = []
    for parity in range(4):
        parts, inlays = [], []
        hue = 0.95 + 0.25 * parity

        # A pillar on the cell's corner, and its capital. The bottom would be flush with the floor.
        verts, faces = box((STRUCTURE["pillar"], STRUCTURE["pillar"], SPRING / 2), drop_bottom=True)
        verts = verts + (0, 0, SPRING / 2)
        parts.append((verts, faces, [PILLAR_COLOR] * len(faces), verts * (0, 0, 1)))
        verts, faces = box((0.055, 0.055, 0.03))
        verts = verts + (0, 0, SPRING)
        parts.append((verts, faces, [hsv(0.12, 0.7, 1.0)] * len(faces), verts * (0, 0, 1)))

        # Arches along the cell's two edges from that corner, with striped voussoirs, X ones and Y ones in
        # complementary colors
        points = pointed_arch(4)
        for direction, rotation in ((0, np.eye(3)), (1, np.array(Matrix.Rotation(math.pi / 2, 3, 'Z')))):
            # No end caps: the ends are inside the pillars. tube() puts 4 vertices around each point.
            verts, faces = tube(points @ rotation.T, rotation[:, 1], 0.022, 0.03, closed=False, caps=False)
            segment = np.arange(len(faces)) // 4
            arch_hue = hue + 0.5 * direction
            colors = np.where((segment % 2 == 0)[:, None], hsv_array(arch_hue, 0.9, 1.0), hsv_array(arch_hue, 0.15, 1.0))
            parts.append((verts, faces, colors, np.repeat(points @ rotation.T, 4, axis=0)))

        # Floor inlays: gold lines along the edges and an 8-point star (two squares, one turned 45 degrees) in the
        # middle. Each at its own height, a fixed fraction of the cell, so no level's inlays are flush with another's.
        for (x0, x1, y0, y1), z in (((0, 1, -0.015, 0.015), 0.004), ((-0.015, 0.015, 0, 1), 0.005)):
            verts = np.array([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)])
            # Gold lines fade by thinning onto their center lines
            collapse = verts * (1, 0, 1) if y0 < 0 else verts * (0, 1, 1)
            inlays.append((verts, np.array([(0, 1, 2, 3)]), [hsv(0.13, 0.8, 1.0)], collapse))
        outer, inner = 0.36, 0.36 * math.cos(math.pi / 4) / math.cos(math.pi / 8)
        star = [(0.5, 0.5, 0.003)]
        for k in range(8):
            for r, a in ((outer, k * math.pi / 4), (inner, (k + 0.5) * math.pi / 4)):
                star.append((0.5 + r * math.cos(a), 0.5 + r * math.sin(a), 0.003))
        # Kite k: the center, the inner corners either side of point k, and point k
        star = np.array(star)
        kites = np.array([(0, 16 if k == 0 else 2 * k, 1 + 2 * k, 2 + 2 * k) for k in range(8)])
        star_hue = 0.55 + 0.25 * parity
        colors = [hsv(star_hue + 0.08 * (k % 2), 0.9, 1.0 if k % 2 else 0.7) for k in range(8)]
        # Stars fade by shrinking onto their centers
        inlays.append((star, orient(star, kites, np.tile((0.0, 0.0, 1.0), (8, 1))), colors,
                       np.tile(star[0], (len(star), 1))))

        variants.append((combine(parts), combine(inlays)))
    return variants


def build_inferno_patch(name, radius=INFERNO_PATCH, square=False, inlays=False, fader=False):
    """One level's arches (or its floor inlays) in the cells within radius cells of the center (or a square block of
    them), in cell units. Cell (i, j) is centered at (i, j), so the corner where build_inferno_cell's pillar and arches
    start is at (i - 1/2, j - 1/2). Every level is a copy of it, which follows the drone around (see add_patch_drivers).
    A fader's mesh has a "collapse" point attribute for its geometry nodes."""
    builder = MeshBuilder()
    collapse = []
    cells = np.arange(-radius, radius + 1)
    i, j = np.meshgrid(cells, cells, indexing='ij')
    inside = np.full(i.shape, True) if square else i ** 2 + j ** 2 <= radius ** 2
    i, j = i[inside], j[inside]
    parity = (i % 2) + 2 * (j % 2)
    for p, variant in enumerate(build_inferno_cell()):
        verts, faces, colors, targets = variant[1] if inlays else variant[0]
        chosen = parity == p
        # The cell's corner
        offsets = np.stack([i[chosen] - 0.5, j[chosen] - 0.5, 0 * i[chosen]], axis=1).astype(float)
        matrices = np.tile(np.eye(3), (len(offsets), 1, 1))
        placed_verts, placed_faces = instances(verts, faces, matrices, offsets)
        builder.add(placed_verts, placed_faces, np.tile(colors, (len(offsets), 1)))
        collapse.append(instances(targets, faces, matrices, offsets)[0])
    mesh = builder.to_mesh(name)
    if fader:
        attribute = mesh.attributes.new("collapse", 'FLOAT_VECTOR', 'POINT')
        attribute.data.foreach_set("vector", np.concatenate(collapse).astype(np.float32).ravel())
    return mesh, builder.face_count()


# Every Inferno expression must evaluate for any input, NaN included. When an expression errors (dividing by zero, log
# of 0 or NaN), Blender switches the driver off for the rest of the session; this froze the faders, and every level
# handover became a jump cut. Starting a flight, or opening the file, at a frame the drone's simulation hasn't cached
# makes the drone camera's location NaN for an evaluation. So: no division or log of anything that can reach 0, and in
# min() and max() the constant goes first, since the evaluator returns the first argument when a comparison fails (as
# it always does with NaN).
NUMBER_LIMIT = "1000000000.0"

# The drone's height above the floor, or its distance outside the region, so from outside only the bigger levels show.
# Clamped, so NaN or infinity comes out as a number.
INFERNO_HEIGHT = (f"min({NUMBER_LIMIT}, max(-{NUMBER_LIMIT}, z, abs(x) - {num(INFERNO_REGION)}, "
                  f"abs(y) - {num(INFERNO_REGION)}))")


def add_follow_drivers(obj, snap, radius, shown):
    """Keep obj (radius from its origin to its edge) around the drone, snapped to multiples of snap, within the region,
    and move it out of sight while `shown` (an expression) is 0."""
    limit = num(max(INFERNO_REGION - radius, 0.0), 12)
    for index, axis in ((0, "x"), (1, "y")):
        add_inferno_driver(obj, index, f"floor(min({limit}, max(-{limit}, {axis})) / {num(snap, 12)} + 0.5) * "
                                       f"{num(snap, 12)}")
    add_inferno_driver(obj, 2, f"-1e7 * (1 - {shown})")


def add_patch_drivers(obj, cell, radius, shown):
    """Keep a patch of one level's cells around the drone, and move it out of sight while `shown` (an expression) is 0.
    Its location snaps to whole 2 x 2 blocks of cells, which is what the pattern and colors repeat over, so moving it
    never changes what's there. A loop triples the drone's height and position about the center, so the next level up
    then lands exactly where this one was, and a wrap moves the drone a whole number of blocks. The patches follow the
    drone throughout INFERNO_REGION, not just the wrap range: when they stayed within it, flying in from outside, the
    first wrap after clicking was a jump cut.

    Without the patches, every level would have to cover all of the wrap range, and each level down has 9 times as
    many cells. A patch only needs to reach as far as you can see (inferno_reach), and no further than where its pillars
    are a few pixels wide (INFERNO_PATCH cells)."""
    add_follow_drivers(obj, 2 * cell, radius * cell, shown)


def add_level_metrics(k, cell):
    """How far the drone is from the nearest of level k's grid lines along X and along Y, and how high it is, in cells:
    fu_<tag>, fv_<tag>, w_<tag>. The lines are at half cells, since cells are centered on the hall's center."""
    inverse = num(1 / cell, 12)
    for axis, name in (("x", "fu"), ("y", "fv")):
        add_inferno_metric(f"{name}_{level_tag(k)}", f"abs({axis} * {inverse} + 0.5 - floor({axis} * {inverse} + 1))")
    add_inferno_metric(f"w_{level_tag(k)}", f"z * {inverse}")


def level_tag(k):
    return f"p{k}" if k >= 0 else f"m{-k}"


def inferno_reach():
    """The metric "reach": how far you can see, in meters. With fog, FOG_REACH fog distances, which follow the drone
    camera's scale; without, CLIP_REACH clip ends."""
    camera = bpy.data.objects["Drone_Camera"]
    if FOG:
        add_inferno_metric("reach", f"{num(FOG_REACH)} * max(0.000001, f * s)",
                           extra={"f": ('SCENE', bpy.context.scene, '["fog_distance"]'), "s": (camera, 'SCALE_AVG')})
    else:
        add_inferno_metric("reach", f"{num(CLIP_REACH)} * max(0.000001, ce)",
                           extra={"ce": ('CAMERA', camera.data, "clip_end")})


def inferno_dissolve():
    """The metric "dissolve": how see-through the biggest level is, 0 to 1 (see INFERNO_DISSOLVE), evenly by how many
    times smaller the drone camera is than at scale 1. Never a log of 0 or a division by 0 (see NUMBER_LIMIT)."""
    solid, gone = INFERNO_DISSOLVE
    add_inferno_metric("dissolve", f"clamp(log(max(1.0, {num(1 / solid, 9)} / max(0.000001, s))) / "
                                   f"{num(math.log(gone / solid), 9)}, 0, 1)",
                       extra={"s": (bpy.data.objects["Drone_Camera"], 'SCALE_AVG')})


def inferno_in_reach(k, cell):
    """An expression that's 1 while some pillar or arch of level k may be within reach, else 0, worked out in cells.
    The distance to the nearest pillar, and to the nearest arcade, is taken as the biggest gap along any one axis, which
    is never more than the true distance. Pillars and capitals stand on the grid's corners within 0.055 cells of them
    and up to 0.55 cells high; arches run along its lines within 0.03 cells of them, 0.41 to 1.01 cells up
    (STRUCTURE)."""
    fu, fv, height = f"fu_{level_tag(k)}", f"fv_{level_tag(k)}", f"w_{level_tag(k)}"
    s = STRUCTURE
    pillars = f"max(max({fu}, {fv}) - {num(0.055 + 0.005, 6)}, {height} - {num(s['pillar_top'] + 0.01, 6)})"
    arches = f"max(min({fu}, {fv}) - {num(s['arch'] + 0.005, 6)}, {num(s['arch_low'] - 0.01, 6)} - {height}, " \
             f"{height} - {num(s['arch_high'] + 0.01, 6)})"
    return f"(min({pillars}, {arches}) < reach * {num(1 / cell, 7)})"


def patch_size_condition(cell, size):
    """An expression that's 1 while patch size `size` (an index into INFERNO_PATCHES) is the smallest one that still
    covers the reach (the metric "reach") at this level, else 0. The biggest patch is used below that too: those
    levels' patch edges are within reach, but their parts are only a few pixels thin there. Neighboring sizes test the
    same rounded number, so exactly one of them shows."""
    boundary = lambda s: num(1 / (cell * INFERNO_PATCH_COVER[s]), 7)
    conditions = []
    if size > 0:
        conditions.append(f"(reach * {boundary(size)} <= 1)")
    if size < len(INFERNO_PATCHES) - 1:
        conditions.append(f"(reach * {boundary(size + 1)} > 1)")
    return " * ".join(conditions)


def fade_group():
    """Geometry nodes that move each vertex toward its "collapse" point, all the way when Fade is 0."""
    group = bpy.data.node_groups.new("Inferno_Fade", 'GeometryNodeTree')
    group.is_modifier = True
    group.interface.new_socket("Geometry", in_out='INPUT', socket_type='NodeSocketGeometry')
    fade = group.interface.new_socket("Fade", in_out='INPUT', socket_type='NodeSocketFloat')
    group.interface.new_socket("Geometry", in_out='OUTPUT', socket_type='NodeSocketGeometry')
    nodes, links = group.nodes, group.links
    group_in, group_out = nodes.new('NodeGroupInput'), nodes.new('NodeGroupOutput')
    collapse = nodes.new('GeometryNodeInputNamedAttribute')
    collapse.data_type = 'FLOAT_VECTOR'
    collapse.inputs["Name"].default_value = "collapse"
    position = nodes.new('GeometryNodeInputPosition')
    toward = nodes.new('ShaderNodeVectorMath')
    toward.operation = 'SUBTRACT'
    remaining = nodes.new('ShaderNodeMath')
    remaining.operation = 'SUBTRACT'
    remaining.inputs[0].default_value = 1.0
    offset = nodes.new('ShaderNodeVectorMath')
    offset.operation = 'SCALE'
    set_position = nodes.new('GeometryNodeSetPosition')
    links.new(collapse.outputs["Attribute"], toward.inputs[0])
    links.new(position.outputs["Position"], toward.inputs[1])
    links.new(group_in.outputs["Fade"], remaining.inputs[1])
    links.new(toward.outputs["Vector"], offset.inputs[0])
    links.new(remaining.outputs["Value"], offset.inputs["Scale"])
    links.new(group_in.outputs["Geometry"], set_position.inputs["Geometry"])
    links.new(offset.outputs["Vector"], set_position.inputs["Offset"])
    links.new(set_position.outputs["Geometry"], group_out.inputs["Geometry"])
    return group, fade.identifier


def add_fader(collection, parent, mesh, name, group, socket, cell, band, fade):
    """An object that takes on whichever level's cells are band to 3 x band times the drone's height, by scale and
    location, and fades it by geometry nodes: whole while the cells are fade[0] times the height, gone at fade[1] times.
    Only the biggest levels next to the drone fade, one or two at a time, so a fader or two that turn into each in turn
    keep the geometry recomputed whenever the drone moves down to a mesh or two."""
    fader = bpy.data.objects.new(name, mesh)
    fader.parent = parent
    fader["scaling_target"] = parent
    collection.objects.link(fader)
    modifier = fader.modifiers.new("Fade", 'NODES')
    modifier.node_group = group
    # The fader's cell size is a metric, named `cell`, so its drivers stay short. Capped at the biggest level: from
    # high up the fader then isn't shown, since that level's own patch is.
    factor = num(INFERNO_LOOP_FACTOR)
    add_inferno_metric(cell, f"min({num(INFERNO_BIGGEST)}, {num(INFERNO_CELL)} * pow({factor}, ceil(log(max(0.000001, "
                             f"{num(band / INFERNO_CELL, 12)} * {INFERNO_HEIGHT}), {factor}))))")
    # The cell size, never 0 or NaN, even read before its driver runs (see NUMBER_LIMIT)
    size = f"max(0.000001, {cell})"
    for index in range(3):
        add_inferno_driver(fader, index, size, path="scale")
    limit = f"max(0, {num(INFERNO_REGION)} - {INFERNO_PATCH} * {size})"
    for index, axis in ((0, "x"), (1, "y")):
        add_inferno_driver(fader, index, f"floor(min({limit}, max(-{limit}, {axis})) / (2 * {size}) + 0.5) * 2 * {size}")
    add_inferno_driver(fader, 2, f"-1e7 * ({cell} < {num(0.999 * band)} * h)")
    first, last = fade
    add_inferno_driver(fader, None, f"clamp(({num(last)} * h / {size} - 1) / {num(last / first - 1)}, 0, 1)",
                       path=f'modifiers["Fade"].properties.inputs.{socket}.value')


def add_inlay_faders(collection, parent, group, socket):
    """Two copies of the inlays that take over each level's inlays while its cells are 3 to 9 and 9 to 27 times the
    drone's height, shrinking them away as the cells grow. The levels' own inlay patches show below 3 times.

    The floor is always just below the drone, so the biggest level's stars would cover more and more of it, and hiding
    them is a jump cut."""
    mesh, faces = build_inferno_patch("Inferno_patch.inlays.fader", inlays=True, fader=True)
    first, last = INFERNO_INLAY_FADE
    for j, band in enumerate((first, INFERNO_LOOP_FACTOR * first)):
        add_fader(collection, parent, mesh, f"Inferno_inlays_fader{j}", group, socket, f"inlay_cell{j}", band,
                  INFERNO_INLAY_FADE)
    return 2 * faces


def build_inferno_floor(collection, parent):
    """The absolute floor, the plane auto scale measures height above, in tiles: as one huge quad, its depth was
    millimeters off near the camera, enough to hide the inlays just above it in some places and not others. Built
    alone, it follows the drone by whole tiles, far enough to always reach past the clip end; otherwise it covers the
    region."""
    if INFERNO_ALONE:
        size, tiles = INFERNO_FLOOR_SIZE, INFERNO_FLOOR_TILES
    else:
        size, tiles = INFERNO_REGION + 300.0, 64
    xs = floor_lines(size, tiles)
    i, j = np.meshgrid(np.arange(tiles), np.arange(tiles), indexing='ij')
    corner = (j * (tiles + 1) + i).ravel()
    builder = MeshBuilder()
    builder.add(np.stack(np.meshgrid(xs, xs, [0.0], indexing='xy'), axis=-1).reshape(-1, 3),
                np.stack([corner, corner + 1, corner + tiles + 2, corner + tiles + 1], axis=1), FLOOR_COLOR)
    floor = bpy.data.objects.new("Inferno_floor", builder.to_mesh("Inferno_floor"))
    floor.parent = parent
    floor["scaling_target"] = parent
    collection.objects.link(floor)
    if INFERNO_ALONE:
        add_follow_drivers(floor, INFERNO_FLOOR_TILE, size, "1")


def floor_lines(size, tiles):
    """Where the floor's tile edges are, from -size to size: evenly spaced, or where that would make tiles over
    INFERNO_FLOOR_TILE across, that wide in the middle (where the drone is, since the floor follows it) and growing
    toward the edges, spaced by a * sinh(b * i). Still one grid, so no T-junctions to crack."""
    if 2 * size / tiles <= INFERNO_FLOOR_TILE * 1.0001:
        return np.linspace(-size, size, tiles + 1)
    half = tiles // 2
    low, high = 1e-6, 1.0
    for _ in range(100):
        b = (low + high) / 2
        low, high = (b, high) if INFERNO_FLOOR_TILE / b * math.sinh(b * half) < size else (low, b)
    return INFERNO_FLOOR_TILE / b * np.sinh(b * np.arange(-half, half + 1))


def build_inferno(collection, config_text):
    parent = bpy.data.objects.new("Inferno", None)
    parent.location = INFERNO_CENTER
    parent.empty_display_size = INFERNO_CELL
    collection.objects.link(parent)
    # The Inferno empty holds the config. Loops and wraps happen about the clicked object's origin, and everything
    # you can see moves with the drone, so clicking anything selects the empty instead (scaling_target).
    parent["scaling_config"] = config_text

    global inferno_tracker, inferno_metrics
    inferno_tracker = bpy.data.objects.new("Inferno_drone", None)
    inferno_tracker.parent = parent
    inferno_tracker.constraints.new('COPY_LOCATION').target = bpy.data.objects["Drone_Camera"]
    inferno_tracker.empty_display_size = 1.0
    collection.objects.link(inferno_tracker)
    inferno_metrics = bpy.data.objects.new("Inferno_metrics", None)
    inferno_metrics.parent = parent
    collection.objects.link(inferno_metrics)
    add_inferno_metric("h", INFERNO_HEIGHT)
    if FOG:
        # The reach reads the scene's fog_distance, which must exist before its driver does
        import fog_look
        fog_look.ensure_fog_properties(bpy.context.scene)
    inferno_reach()
    if EARTH:
        inferno_dissolve()
    for k in INFERNO_LEVELS:
        add_level_metrics(k, INFERNO_CELL * INFERNO_LOOP_FACTOR ** -k)

    build_inferno_floor(collection, parent)

    # A level shows while its cells are at least 1/INFERNO_FINE of the drone's height: its arches and pillars while any
    # of them is within reach, in the smallest patch that covers it, its inlays up to INFERNO_INLAY_FADE[0] times the
    # height, when the faders take over and shrink them away.
    def level_object(name, mesh, cell, radius, shown):
        obj = bpy.data.objects.new(name, mesh)
        obj.scale = [cell] * 3
        obj.parent = parent
        obj["scaling_target"] = parent
        collection.objects.link(obj)
        if EARTH and cell == INFERNO_BIGGEST and not name.endswith(".inlays"):
            # The biggest level's arches and pillars dissolve (set_fog_look gives them Fog_look_dissolve), and hide
            # once they're gone
            obj["dissolve"] = 0.0
            add_inferno_driver(obj, None, "dissolve", path='["dissolve"]')
            shown = f"(dissolve < 0.999) * {shown}"
        add_patch_drivers(obj, cell, radius, shown)

    faces = [0] * len(INFERNO_PATCHES)
    for size, (radius, square, suffix) in enumerate(INFERNO_PATCHES):
        mesh, count = build_inferno_patch("Inferno_patch" + suffix, radius, square)
        faces[size] = count
        for k in INFERNO_LEVELS:
            cell = INFERNO_CELL * INFERNO_LOOP_FACTOR ** -k
            level_object(f"Inferno{k:+d}{suffix}", mesh, cell, radius,
                         f"(h < {num(INFERNO_FINE * cell, 12)}) * {inferno_in_reach(k, cell)} * "
                         f"{patch_size_condition(cell, size)}")
    mesh, inlay_faces = build_inferno_patch("Inferno_patch.inlays", inlays=True)
    for k in INFERNO_LEVELS:
        cell = INFERNO_CELL * INFERNO_LOOP_FACTOR ** -k
        level_object(f"Inferno{k:+d}.inlays", mesh, cell, INFERNO_PATCH, f"(h < {num(INFERNO_FINE * cell, 12)}) * "
                     f"(h > {num(cell / INFERNO_INLAY_FADE[0], 12)})")

    group, socket = fade_group()
    fader_faces = add_inlay_faders(collection, parent, group, socket)

    # Faces drawn at the default fog, scale 1 at 9 m up (the reach is then about 57 times the height): arches of levels
    # from 1/32 of the height to 1/6 of the reach in the biggest patch, then about 1.3 levels in the middle size and 1.2
    # in the smallest; inlays over 32 x 3, a power of 3, plus the faders
    reach = FOG_REACH * FOG_DISTANCE / 9
    return round(math.log(reach / INFERNO_PATCH_COVER[1] * INFERNO_FINE, INFERNO_LOOP_FACTOR) * faces[0]
                 + 1.3 * faces[1] + 1.2 * faces[2]
                 + math.log(INFERNO_FINE * INFERNO_INLAY_FADE[0], INFERNO_LOOP_FACTOR) * inlay_faces + fader_faces
                 + 2 * INFERNO_FLOOR_TILES ** 2)


# --- Terraces (the original Inferno) -----------------------------------------------------------------------------

# The Inferno as first built (2026-10-26), before it became one flat floor: a square funnel of terraced arcades
# narrowing down to its apex. Scale only follows the height above the apex, so laps around a terrace keep it, and each
# terrace is half the size of the one above. Like the Gyre, one mesh holds one terrace, with linked copies scaled by
# powers of 2 about the apex. The level mesh spans heights 1 to 2 above the apex, in bays of 1. Its footprint reaches 4
# bays from the axis, around a hole 2 bays wide for the next level down.

def terrace_grid(i):
    """Where grid line i of the bays is. The outermost and innermost ones are pulled in a little, so their pillars
    stand clear of the riser wall and fully on the floor's edge."""
    return {-4: -3.95, -2: -2.06, 2: 2.06, 4: 3.95}.get(i, float(i))


def in_annulus(x, y, inner=2.0):
    return max(abs(x), abs(y)) >= inner


def build_terrace_level():
    """One terrace of the original Inferno, spanning heights 1 to 2, around the hole the next one fits in."""
    builder = MeshBuilder()

    def hue_at(x, y):
        return math.atan2(y, x) / (2 * math.pi)

    # Floor slab, between the hole (the next level's footprint) and the riser, with rainbow checker tiles
    lip, edge = 2.015, 4.1
    coords = np.array([-edge, -3.5, -3.0, -2.5, -lip, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, lip, 2.5, 3.0, 3.5, edge])
    for z, facing in ((1.0, 1.0), (0.92, -1.0)):
        verts, faces, colors = [], [], []
        for i in range(len(coords) - 1):
            for j in range(len(coords) - 1):
                x0, x1, y0, y1 = coords[i], coords[i + 1], coords[j], coords[j + 1]
                if not in_annulus((x0 + x1) / 2, (y0 + y1) / 2, lip):
                    continue
                n = len(verts)
                verts += [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
                faces.append((n, n + 1, n + 2, n + 3) if facing > 0 else (n + 3, n + 2, n + 1, n))
                checker = (i + j) % 2
                if facing > 0:
                    colors.append(hsv(hue_at((x0 + x1) / 2, (y0 + y1) / 2) + 0.04 * checker, 0.8, 1.0 if checker else 0.5))
                else:
                    colors.append(hsv(0.75, 0.5, 0.15))
        builder.add(verts, faces, colors)
    for distance, facing in ((lip, -1), (edge, 1)):
        for side in range(4):
            rotation = np.array(Matrix.Rotation(side * math.pi / 2, 3, 'Z'))
            verts = np.array([(distance, -distance, 0.92), (distance, distance, 0.92), (distance, distance, 1.0),
                              (distance, -distance, 1.0)]) @ rotation.T
            builder.add(verts, orient(verts, np.array([(0, 1, 2, 3)]), facing * rotation[:, :1].T),
                        hsv(0.13, 0.4, 0.9))

    # Riser walls: stained glass inside, dark outside. Each side's wall runs into the next one's corner, so no two
    # overlap.
    rows = np.array([0.96, 1.2, 1.44, 1.68, 1.96])
    columns = np.linspace(-4.0, 4.0, 33)
    for side in range(4):
        rotation = np.array(Matrix.Rotation(side * math.pi / 2, 3, 'Z'))
        inward = -rotation[:, 0]
        verts, faces, colors = [], [], []
        for c in range(32):
            for r in range(4):
                n = len(verts)
                verts += [(4.0, columns[c], rows[r]), (4.0, columns[c + 1], rows[r]), (4.0, columns[c + 1], rows[r + 1]),
                          (4.0, columns[c], rows[r + 1])]
                faces.append((n, n + 1, n + 2, n + 3))
                middle = rotation @ np.array((4.0, (columns[c] + columns[c + 1]) / 2, 0))
                colors.append(hsv(hue_at(middle[0], middle[1]) + 0.5 + 0.08 * ((c + r) % 3), 0.9,
                                  1.0 if (c // 2 + r) % 2 else 0.6))
        verts = np.array(verts) @ rotation.T
        builder.add(verts, orient(verts, np.array(faces), np.tile(inward, (len(faces), 1))), colors)
        for quad, normal, color in (
                ([(4.04, -4.0, 0.96), (4.04, 4.04, 0.96), (4.04, 4.04, 1.96), (4.04, -4.0, 1.96)], (1, 0, 0),
                 hsv(0.75, 0.5, 0.15)),
                ([(4.0, -4.0, 1.96), (4.04, -4.0, 1.96), (4.04, 4.04, 1.96), (4.0, 4.04, 1.96)], (0, 0, 1),
                 hsv(0.12, 0.6, 1.0))):
            verts = np.array(quad) @ rotation.T
            builder.add(verts, orient(verts, np.array([(0, 1, 2, 3)]), (rotation @ np.array(normal))[None]), color)

    # Pillars with capitals at the bay corners
    points = [(terrace_grid(i), terrace_grid(j)) for i in range(-4, 5) for j in range(-4, 5)
              if in_annulus(i, j)]
    for x, y in points:
        verts, faces = box((0.045, 0.045, (TERRACE_SPRING - 0.97) / 2))
        builder.add(verts + (x, y, (TERRACE_SPRING + 0.97) / 2), faces, hsv(0.12, 0.25, 1.0))
        verts, faces = box((0.065, 0.065, 0.035))
        builder.add(verts + (x, y, TERRACE_SPRING), faces, hsv(0.12, 0.5, 1.0))

    def arch(start, end, color):
        """A half-ellipse from start to end (at TERRACE_SPRING height) up to TERRACE_APEX"""
        start, end = np.array(start), np.array(end)
        s = np.linspace(0, math.pi, 13)
        middle = (start + end) / 2
        points = (middle[None] + (start - middle)[None] * np.cos(s)[:, None]
                  + np.array((0, 0, TERRACE_APEX - TERRACE_SPRING))[None] * np.sin(s)[:, None])
        across = np.cross(end - start, (0, 0, 1))
        verts, faces = tube(points, across / np.linalg.norm(across), 0.028, 0.034, closed=False)
        builder.add(verts, faces, color)

    # Arches along the bay edges, rainbow around the funnel
    for i in range(-4, 5):
        for j in range(-4, 5):
            for di, dj in ((1, 0), (0, 1)):
                if i + di > 4 or j + dj > 4:
                    continue
                if not (in_annulus(i, j) and in_annulus(i + di, j + dj) and in_annulus(i + di / 2, j + dj / 2)):
                    continue
                start = (terrace_grid(i), terrace_grid(j), TERRACE_SPRING)
                end = (terrace_grid(i + di), terrace_grid(j + dj), TERRACE_SPRING)
                arch(start, end, hsv(hue_at(i + di / 2, j + dj / 2), 0.9, 1.0))

    # Vault ribs across each bay, with a boss where they cross and a lantern hanging from it
    bays = 0
    for i in range(-4, 4):
        for j in range(-4, 4):
            if not in_annulus(i + 0.5, j + 0.5):
                continue
            bays += 1
            corners = [(terrace_grid(i + a), terrace_grid(j + b)) for a in (0, 1) for b in (0, 1)]
            hue = hue_at(i + 0.5, j + 0.5)
            for (x0, y0), (x1, y1) in ((corners[0], corners[3]), (corners[1], corners[2])):
                arch((x0, y0, TERRACE_SPRING), (x1, y1, TERRACE_SPRING), hsv(hue + 0.5, 0.8, 1.0))
            center = np.array((sum(c[0] for c in corners) / 4, sum(c[1] for c in corners) / 4, TERRACE_APEX))
            verts, faces = box((0.05, 0.05, 0.05))
            builder.add(verts + center, faces, hsv(0.12, 0.5, 1.0))
            verts, faces = box((0.006, 0.006, 0.09))
            builder.add(verts + center - (0, 0, 0.09), faces, hsv(0.12, 0.2, 0.8))
            verts, faces = octahedron(0.05)
            builder.add(verts + center - (0, 0, 0.22), faces, hsv(hue + 0.25, 0.3, 1.0))
    assert bays == 48

    return builder.to_mesh("Terrace_level"), builder.face_count()


def build_terraces(collection, config_text):
    mesh, faces = build_terrace_level()
    parent = bpy.data.objects.new("Terraces", None)
    parent.location = TERRACES_CENTER
    parent.empty_display_size = TERRACES_BAY
    collection.objects.link(parent)
    for k in TERRACES_LEVELS:
        obj = bpy.data.objects.new(f"Terraces{k:+d}", mesh)
        obj.scale = [TERRACES_BAY * TERRACES_LOOP_FACTOR ** -k] * 3
        obj.parent = parent
        obj["scaling_config"] = config_text
        collection.objects.link(obj)
    return faces * len(TERRACES_LEVELS)



# --- Fog look (EEVEE) ---------------------------------------------------------------------------------------------

# --fog: the blue aerial-perspective fog of tools/fog_look.py (shared with eternal_return.blend), for
# the Rendered viewport. Solid mode's only fog is a grey volume.


def set_fog_look(collections):
    """The fog on every mesh of the collections, with its controls on the scene (fog_distance, fog_color), plus what
    these maps want: EEVEE without shadows or ray tracing, which emission-only materials don't need, and 3D views in
    Rendered mode."""
    import fog_look
    scene = bpy.context.scene
    meshes = [o for c in collections for o in c.objects if o.type == 'MESH']
    fog_look.ensure_fog_look(scene, meshes, earth=EARTH)
    # Objects with a "dissolve" property (the --earth Inferno's biggest level) share their meshes with other levels, so
    # they get Fog_look_dissolve on an object material slot
    dissolving = [o for o in meshes if "dissolve" in o]
    if dissolving:
        material = fog_look.dissolve_material(bpy.data.node_groups[fog_look.GROUP])
        for obj in dissolving:
            obj.material_slots[0].link = 'OBJECT'
            obj.material_slots[0].material = material
    scene.render.engine = 'BLENDER_EEVEE'
    scene.eevee.use_shadows = False
    scene.eevee.use_raytracing = False
    scene.eevee.taa_samples = 4
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                area.spaces[0].shading.type = 'RENDERED'


# --- Scaling configs ----------------------------------------------------------------------------------------------

def json_number(value):
    value = float(value)
    return f"{value:.6f}" if 0 < abs(value) < 0.001 else repr(value)


def json_vector(values):
    return "[" + ", ".join(json_number(v) for v in values) + "]"


def config_json(loop=False, loop_factor=10.0, wrap=False, wrap_split_axes=False, wrap_range=(-10.0, 10.0),
                wrap_axes=(True, True, True), wrap_ranges=((-10.0, 10.0),) * 3, wrap_rotation=(0.0, 0.0, 0.0),
                wrap_pivot=None, auto_scale=False, auto_scale_mesh=False, auto_scale_split_axes=False,
                auto_scale_axes=(True, True, True), auto_scale_rotation=(0.0, 0.0, 0.0), min_scale=0.000001,
                max_scale=33000000.0):
    """A full scaling config, laid out like eternal_return/default_config.json."""
    b = lambda value: "true" if value else "false"
    pivot = "null" if wrap_pivot is None else json_vector(wrap_pivot)
    return f"""{{
    "loop": {b(loop)},
    "loop_factor": {json_number(loop_factor)},

    "wrap": {b(wrap)},
    "wrap_config": {{
        "wrap_split_axes": {b(wrap_split_axes)},
        "wrap_range": {json_vector(wrap_range)},

        "wrap_split_axes_x": {b(wrap_axes[0])},
        "wrap_range_x": {json_vector(wrap_ranges[0])},

        "wrap_split_axes_y": {b(wrap_axes[1])},
        "wrap_range_y": {json_vector(wrap_ranges[1])},

        "wrap_split_axes_z": {b(wrap_axes[2])},
        "wrap_range_z": {json_vector(wrap_ranges[2])},

        "wrap_rotation": {json_vector(wrap_rotation)},
        "wrap_pivot": {pivot}
    }},

    "auto_scale": {b(auto_scale)},
    "auto_scale_config": {{
        "auto_scale_mesh": {b(auto_scale_mesh)},
        "auto_scale_split_axes": {b(auto_scale_split_axes)},

        "auto_scale_x": {b(auto_scale_axes[0])},
        "auto_scale_y": {b(auto_scale_axes[1])},
        "auto_scale_z": {b(auto_scale_axes[2])},

        "auto_scale_rotation": {json_vector(auto_scale_rotation)}
    }},

    "min_scale": {json_number(min_scale)},
    "max_scale": {json_number(max_scale)}
}}
"""



CONFIGS = {
    # Text name: (file name, config)
    # Free flight between zones: nothing is selected, so only the scale limits matter
    "default_config": (f"default_config_{MAP_NAME}", config_json()),
    # Auto scale toward the center, and loop by one turn whenever the drone leaves the 1/4x to 1x band
    "gyre_config": ("gyre_config", config_json(loop=True, loop_factor=GYRE_LOOP_FACTOR, auto_scale=True,
                                               min_scale=LOOP_MARGIN / GYRE_LOOP_FACTOR, max_scale=1.0)),
    # Auto scale toward the habitat's axis: its local X, so Y and Z measured along the habitat's own turned axes. Loop
    # by one level whenever the drone leaves the 1/2x to 1x band, and wrap by the biggest level's period along the
    # axis, since each loop doubles the drone's distance along it too.
    "habitat_config": ("habitat_config", config_json(
        loop=True, loop_factor=HABITAT_LOOP_FACTOR, wrap=True, wrap_split_axes=True, wrap_axes=(True, False, False),
        wrap_ranges=((-HABITAT_WRAP, HABITAT_WRAP), (-10.0, 10.0), (-10.0, 10.0)), wrap_rotation=HABITAT_ROTATION_DEG,
        auto_scale=True, auto_scale_split_axes=True, auto_scale_axes=(False, True, True),
        auto_scale_rotation=HABITAT_ROTATION_DEG, min_scale=LOOP_MARGIN / HABITAT_LOOP_FACTOR, max_scale=1.0)),
    # Auto scale by height above the floor only, loop by one level whenever the drone leaves the 1/3x to 1x band, and
    # wrap by two of the coarsest cells, since each loop triples the drone's distance from the center too
    # The original Inferno: auto scale by height above the apex only, and loop by one terrace whenever the drone leaves
    # the 1/2x to 1x band
    "terraces_config": ("terraces_config", config_json(
        loop=True, loop_factor=TERRACES_LOOP_FACTOR, auto_scale=True, auto_scale_split_axes=True,
        auto_scale_axes=(False, False, True), min_scale=LOOP_MARGIN / TERRACES_LOOP_FACTOR, max_scale=1.0)),
    # Its own file with --earth: the other Inferno builds in the same folder read inferno_config
    "inferno_config": ("inferno_config_earth" if EARTH else "inferno_config", config_json(
        loop=True, loop_factor=INFERNO_LOOP_FACTOR, wrap=True, wrap_split_axes=True, wrap_axes=(True, True, False),
        wrap_ranges=((-INFERNO_WRAP, INFERNO_WRAP), (-INFERNO_WRAP, INFERNO_WRAP), (-10.0, 10.0)), auto_scale=True,
        auto_scale_split_axes=True, auto_scale_axes=(False, False, True), min_scale=LOOP_MARGIN / INFERNO_LOOP_FACTOR,
        max_scale=1.0)),
}


def write_configs():
    texts = {}
    for name, (file_name, content) in CONFIGS.items():
        if name != "default_config" and name.removesuffix("_config") not in ZONES:
            continue
        with open(os.path.join(OUTPUT_DIR, file_name), "w") as f:
            f.write(content)
        text = bpy.data.texts.get(name) or bpy.data.texts.new(name)
        text.clear()
        text.write(content)
        texts[name] = text
    return texts


# --- Scene --------------------------------------------------------------------------------------------------------

def aim_drone(location, target):
    """Put the Drone at location, turned so Drone_Camera looks at target with world Z up."""
    drone = bpy.data.objects["Drone"]
    camera = bpy.data.objects["Drone_Camera"]
    camera_in_drone = (camera.matrix_parent_inverse @ camera.matrix_basis).to_3x3().normalized()
    camera_rotation = (target - location).to_track_quat('-Z', 'Y').to_matrix()
    drone.rotation_euler = (camera_rotation @ camera_in_drone.inverted()).to_euler('XYZ')
    drone.location = location


def set_viewport_shading():
    """Solid mode colored by the "Col" attribute, in every 3D view and for Workbench renders, lit by the map's sun
    (tools/solid_sun.py), or a MatCap without one. And no outline around the selected
    object, which would outline whatever the drone clicks. The background (the sky) and
    the world color are the template's, the user's: this made them black, over the blue the user had chosen."""
    shadings = [scene.display.shading for scene in bpy.data.scenes]
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                shadings.append(area.spaces[0].shading)
                area.spaces[0].overlay.show_outline_selected = False
    for shading in shadings:
        shading.type = 'SOLID'
        shading.light = 'MATCAP'
        shading.studio_light = 'basic_bright.exr'
        shading.color_type = 'VERTEX'
        # Screen-space cavity looks the same at every scale. World-space cavity has a fixed size, so it would change on
        # loop jumps.
        shading.show_cavity = True
        shading.cavity_type = 'SCREEN'
        shading.show_object_outline = False
    import solid_sun
    if solid_sun.sun_object(bpy.context.scene):
        # Lit from the map's sun, fixed in the world, rather than by the MatCap, which turns with the view
        solid_sun.apply(bpy.context.scene)


def add_sky():
    """The sky with its sun, in Solid mode and the Rendered viewport (tools/sky.py), if
    the template has a sun: after the fog, whose sky light it takes over. It also turns Relationship Lines off, the
    dashed lines from the hall's empty to each patch parented to it, which looked like tendrils coming out of the
    clicked object."""
    import sky
    if sky.sun_object(bpy.context.scene):
        print(sky.apply(bpy.context.scene))


def main():
    check_parts()
    scene = bpy.context.scene

    # What the user changed in the map since the last build, which rebuilding it would lose: settings are applied to
    # the new one, and changes to the map itself stop the build (unless --overwrite-map-changes). See user_settings.py.
    import user_settings
    kept = user_settings.user_changes(OUTPUT_PATH, allow_map_changes="--overwrite-map-changes" in ARGS)

    # The template's sample torus would sit inside the Gyre, and its configs aren't used here
    for name in ("TwistedTorus.002",):
        if name in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[name])
    for name in ("loop_config", "plane_config"):
        if name in bpy.data.texts:
            bpy.data.texts.remove(bpy.data.texts[name])

    texts = write_configs()

    builders = {"gyre": build_gyre, "habitat": build_habitat, "inferno": build_inferno, "terraces": build_terraces}
    faces = {}
    for name in ZONES:
        collection = bpy.data.collections.new(name)
        scene.collection.children.link(collection)
        faces[name] = builders[name](collection, texts[f"{name}_config"])

    # The template's own external Texts are relative to its folder. Made absolute, they still resolve after saving
    # somewhere else.
    for text in bpy.data.texts:
        if text.filepath.startswith("//"):
            text.filepath = bpy.path.abspath(text.filepath)

    set_viewport_shading()
    if FOG:
        set_fog_look([bpy.data.collections[name] for name in ZONES])
    add_sky()

    # The add-on's default clip, which the user flies with (see CLIP_END). The zones are only 7 km apart, so they see
    # each other; the Inferno is also built alone (--zones inferno) for that reason.
    scene.control_settings.default_clip_start = CLIP_START
    camera = bpy.data.objects["Drone_Camera"]
    camera.data.clip_start = CLIP_START
    camera.data.clip_end = CLIP_END

    if "gyre" in ZONES:
        # Start on the first course just outside turn 0, 55 m out, looking in at the center
        aim_drone(GYRE_CENTER + Vector(GYRE_BAND * arm_points(gyre_arms()[0], -0.22)[0]), GYRE_CENTER)
    elif "inferno" in ZONES:
        # Among the arches of the 9 m level, looking along the hall
        aim_drone(INFERNO_CENTER + START_AT, INFERNO_CENTER + START_LOOK)
    elif "habitat" in ZONES:
        # Outside the biggest habitat, looking at its middle
        habitat = bpy.data.objects["Habitat"].matrix_world
        aim_drone(habitat @ Vector((0.0, 450.0, 550.0)), habitat @ Vector((0.0, 0.0, 0.0)))
    elif "terraces" in ZONES:
        # Above level 0's terrace, looking into the funnel
        aim_drone(TERRACES_CENTER + Vector((0.0, -26.0, 14.0)), TERRACES_CENTER + Vector((0.0, 0.0, 4.0)))

    for line in user_settings.apply_settings(kept):
        print("KEPT the user's", line)

    # Evaluate every driver once, so the file stores their values: the Inferno's metrics were saved as 0, and a fader
    # that read one before its driver ran divided by it
    bpy.context.view_layer.update()
    bpy.ops.wm.save_as_mainfile(filepath=OUTPUT_PATH)

    # Point the Texts at their files only now, so the paths can be relative to the saved .blend
    for name, text in texts.items():
        text.filepath = "//" + CONFIGS[name][0]
    bpy.ops.wm.save_mainfile()
    user_settings.record_build(OUTPUT_PATH)

    print("SAVED", OUTPUT_PATH)
    print("faces drawn:", ", ".join(f"{name} {count:,}" for name, count in faces.items()),
          f"total {sum(faces.values()):,}")

    # Record the build for the live preview and the iteration timelapse. This moves the drone, after saving. Not for
    # test builds (NO_SNAPSHOT=1), which would replace what the live preview shows.
    if os.environ.get("NO_SNAPSHOT"):
        return
    import inferno_views
    import iteration_log
    inferno_views.CLIP = (CLIP_START, CLIP_END)
    iteration_log.snapshot(MAP_NAME, os.environ.get("ITERATION_NOTE", "rebuilt"), views=zone_views(inferno_views))


def drone_view(location, target, scale):
    """A snapshot view (see iteration_log): the drone at location, looking at target, at scale, with the user's clip
    (CLIP_START to CLIP_END times the scale). The Habitat's and Inferno's patches follow the drone, so it has to be
    there."""
    def place():
        drone, camera = bpy.data.objects["Drone"], bpy.data.objects["Drone_Camera"]
        camera_in_drone = (camera.matrix_parent_inverse @ camera.matrix_basis).to_3x3().normalized()
        rotation = (Vector(target) - Vector(location)).to_track_quat('-Z', 'Y').to_matrix()
        drone.rotation_euler = (rotation @ camera_in_drone.inverted()).to_euler('XYZ')
        drone.scale = (scale, scale, scale)
        camera.data.clip_start, camera.data.clip_end = CLIP_START * scale, CLIP_END * scale
        bpy.context.view_layer.update()
        drone.location += Vector(location) - camera.matrix_world.translation
        bpy.context.view_layer.update()
        return camera
    return place


def zone_views(inferno_views):
    """Fixed views for the map's first zone, at the scale its auto scale gives there"""
    if "inferno" in ZONES:
        return inferno_views.views()
    if "gyre" in ZONES:
        # Scale 1 at 40 m from the center, the outside of turn 0
        arm = gyre_arms()[0]
        outside = GYRE_CENTER + Vector(GYRE_BAND * arm_points(arm, -0.3)[0])
        inside = GYRE_CENTER + Vector(GYRE_BAND * arm_points(arm, 0.45)[0])
        middle = GYRE_CENTER + Vector((2.0, 1.0, 1.5))
        return {"approach": drone_view(outside, GYRE_CENTER, outside.length / 40),
                "inside": drone_view(inside, GYRE_CENTER, inside.length / 40),
                "outward": drone_view(middle, middle * 30, middle.length / 40)}
    if "habitat" in ZONES:
        # Scale 1 at 200 m from the axis, level 0's radius
        habitat = bpy.data.objects["Habitat"].matrix_world
        def at(local, target, distance):
            return drone_view(habitat @ Vector(local), habitat @ Vector(target), distance / 200)
        return {"outside": at((0.0, 450.0, 550.0), (0.0, 0.0, 0.0), 710.0),
                "inside": at((0.0, 0.0, 150.0), (400.0, 0.0, 110.0), 150.0),
                "axis": at((0.0, 4.0, 3.0), (200.0, 2.0, 1.0), 5.0)}
    if "terraces" in ZONES:
        # Scale 1 at 32 m above the apex
        c = TERRACES_CENTER
        return {"funnel": drone_view(c + Vector((0.0, -50.0, 40.0)), c, 40 / 32),
                "terrace": drone_view(c + Vector((0.0, -26.0, 11.0)), c + Vector((20.0, -24.0, 11.0)), 11 / 32),
                "down": drone_view(c + Vector((0.0, -12.0, 20.0)), c, 20 / 32)}
    return None


if __name__ == "__main__":
    main()
