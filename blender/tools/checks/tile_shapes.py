"""Does Tile Selected Object lay shapes out as they are (layout.laid_out(), and an object's own faces)? By the repo's
working copy of the add-on, about 35 s:

    Blender -b --python-exit-code 1 --python tools/checks/tile_shapes.py

The installed add-on is only where the core's wheel is found (BLENDER_USER_RESOURCES=<profile>, tools/install_test.sh;
PYTHONPATH and --python-use-system-env do too).
- monkeys(): Blender's monkey at every count, with its small holes filled (what a Penrose floor's smooth surface needs)
  and as it is. It has what went wrong: its eyes touch its head at a point alone (QuadriFlow never came back at 250
  faces), its eye sockets are open, and at some counts two corners of a face land at one place.
- mirrored(): an object with a negative scale, its own or its parent's, by each kind of tiles. Until 25 December 2026 it
  came out turned inside out, and the map's frames stood into it.
- merged(): overlapping parts made one surface (Merge Parts), and a tiny object. Until 25 December 2026 QuadriFlow
  refused both, nearly always: it takes no edge shorter than 1e-4 units, and voxels round a curve have some.
Prints TILE SHAPES lines as it starts and ends each, then TILE SHAPES PASS or FAIL. A layout that isn't back in a minute
ends Blender with a traceback and no such last line: a FAIL too.
"""
import faulthandler
import importlib
import math
import os
import sys
import types

import bpy
import numpy as np
from mathutils import Euler, Vector

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PACKAGE = "eternal_return"
COUNTS = (50, 100, 140, 150, 200, 250, 350, 380, 480, 500, 1000)
SECONDS = 60

package = types.ModuleType(PACKAGE)
package.__path__ = [os.path.join(REPO, PACKAGE)]
sys.modules[PACKAGE] = package
layout = importlib.import_module(PACKAGE + ".layout")
tile_object = importlib.import_module(PACKAGE + ".tile_object")
failed = 0


def check(name, lay, wrong_with):
    """A shape laid out (lay: its mesh), what's wrong with it said (wrong_with: of a mesh, a list)"""
    global failed
    print(f"TILE SHAPES {name} ...", flush=True)
    faulthandler.dump_traceback_later(SECONDS, exit=True)
    try:
        mesh = lay()
        wrong = [] if np.isfinite(layout.points_of(mesh)).all() else ["points that aren't numbers"]
        wrong += wrong_with(mesh)
        found = ", ".join(wrong) or f"ok, {len(mesh.polygons)} faces"
    except Exception as error:
        wrong = found = f"{type(error).__name__}: {error}"
    faulthandler.cancel_dump_traceback_later()
    failed += bool(wrong)
    print(f"TILE SHAPES {name}: {'FAILED: ' if wrong else ''}{found}", flush=True)


def monkeys():
    bpy.ops.mesh.primitive_monkey_add(size=2.0)
    monkey = bpy.context.active_object
    for fill in (True, False):
        def wrong_with(mesh, fill=fill):
            wrong = ["faces that aren't quads"] if any(len(p.vertices) != 4 for p in mesh.polygons) else []
            return wrong + (["open edges"] if fill and layout.open_corners(mesh).any() else [])

        for count in COUNTS:
            check(f"{count} faces, holes {'filled' if fill else 'left'}",
                  lambda: layout.laid_out(monkey, count, fill=fill)[0], wrong_with)


KINDS = {"quads": lambda obj: layout.laid_out(obj, 300)[0],
         "triangles": lambda obj: layout.laid_out(obj, 300, chart="loop", triangles=True)[0],
         "its own faces": lambda obj: tile_object.own_faces(obj, bpy.context.evaluated_depsgraph_get())}


def holds(mesh):
    """The mesh's volume: negative if its faces look inward"""
    mesh.calc_loop_triangles()
    corners = layout.points_of(mesh)[np.array([t.vertices for t in mesh.loop_triangles])]
    return float(np.einsum("tk,tk->", corners[:, 0], np.cross(corners[:, 1], corners[:, 2]))) / 6.0


def looks_up(mesh):
    return float(np.mean([p.normal.z for p in mesh.polygons]))


def mirrored():
    def ball(mesh):
        return [] if 3.8 < holds(mesh) < 4.6 else [f"it holds {holds(mesh):.2f}, not 4.2"]

    def sheet(mesh):
        return [] if looks_up(mesh) > 0.9 else [f"it looks up by {looks_up(mesh):.2f}, not 1"]

    for add, wrong_with in ((bpy.ops.mesh.primitive_uv_sphere_add, ball), (bpy.ops.mesh.primitive_grid_add, sheet)):
        for scale, parents in (((1, 1, 1), 1), ((-1, 1, 1), 1), ((-1, -1, 1), 1), ((1, 1, 1), -1), ((1, -1, 1), -1)):
            bpy.ops.object.empty_add()
            parent = bpy.context.object
            parent.scale.x = parents
            add()
            obj = bpy.context.object
            obj.scale, obj.parent = scale, parent
            bpy.context.view_layer.update()
            for kind, lay in KINDS.items():
                check(f"{obj.name} scaled {scale}{' in a mirrored parent' if parents < 0 else ''}, {kind}",
                      lambda: lay(obj), wrong_with)


def merged():
    def whole(wanted):
        """One closed surface that holds so much"""
        def wrong_with(mesh):
            wrong = ["open edges"] if layout.open_corners(mesh).any() else []
            return wrong + ([] if abs(holds(mesh) / wanted - 1.0) < 0.03 else [f"it holds {holds(mesh)}, not {wanted}"])
        return wrong_with

    # Two cubes of 8, less what they share
    by, turned = Vector((1.0, 0.0, 0.0)), Euler((0.3, 0.4, 0.5))
    bpy.ops.mesh.primitive_cube_add(rotation=turned)
    first = bpy.context.object
    bpy.ops.mesh.primitive_cube_add(rotation=turned, location=by)
    first.select_set(True)
    bpy.ops.object.join()
    cubes = bpy.context.object
    shared = math.prod(2.0 - abs(x) for x in turned.to_matrix().transposed() @ by)
    check("two turned cubes merged", lambda: layout.laid_out(cubes, 1000, merge=True)[0], whole(16.0 - shared))

    bpy.ops.mesh.primitive_uv_sphere_add()
    ball = bpy.context.object
    ball.scale = (0.002,) * 3
    bpy.context.view_layer.update()
    check("a ball 4 mm across", lambda: layout.laid_out(ball, 1000)[0], whole(4.0 / 3.0 * math.pi * 0.002 ** 3))


monkeys()
mirrored()
merged()
print(f"TILE SHAPES FAIL ({failed})" if failed else "TILE SHAPES PASS", flush=True)
sys.exit(1 if failed else 0)
