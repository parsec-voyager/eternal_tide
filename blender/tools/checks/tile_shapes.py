"""Does Tile Selected Object lay shapes out as they are (layout.laid_out(), and an object's own faces)? By the repo's
working copy of the add-on, about 45 s:

    Blender -b --python-exit-code 1 --python tools/checks/tile_shapes.py

The installed add-on is only where the core's wheel is found (BLENDER_USER_RESOURCES=<profile>, tools/install_test.sh;
PYTHONPATH and --python-use-system-env do too).
- monkeys(): Blender's monkey at every count, with its small holes filled (what a Penrose floor's smooth surface needs)
  and as it is. It has what went wrong: its eyes touch its head at a point alone (QuadriFlow never came back at 250
  faces), its eye sockets are open, and at some counts two corners of a face land at one place.
- mirrored(): an object with a negative scale, its own or its parent's, by each kind of tiles. Until 25 December 2026 it
  came out turned inside out, and the map's frames stood into it.
- turned(): its own faces, some of them turned inside out: all out again, and a mesh that looks in left looking in.
  Until 25 December 2026 a turned face's floor and frames stood into the shape, and by it a smooth surface had slits.
- merged(): overlapping parts made one surface (Merge Parts), and a tiny object. Until 25 December 2026 QuadriFlow
  refused both, nearly always: it takes no edge shorter than 1e-4 units, and voxels round a curve have some.
- few(): plain shapes in few tiles, and a strip one tile wide. Until 25 December 2026 QuadriFlow gave up on some, laid
  three faces at an edge of others, and the strip, with no corner off its edges, failed with numpy's words. Until 27
  December 2026 a layout with no numbers for corners, which it makes by chance, ended in an error.
- pinched(): an object of two parts that meet in a corner alone, its own faces: no smooth surface goes through there, and
  what to do is said. Until 29 December 2026 the engine's own words were ("the fit: Bad(...)").
- pinched(): two parts that meet in a corner alone, by their own faces: no smooth surface goes round such a corner, and
  what to do instead is said. Until 29 December 2026 it was the engine's own words, `the fit: Bad("face 0: ...")`.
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


def turned():
    """Its own faces, some turned inside out: wound as the most of each part are"""
    for add in (bpy.ops.mesh.primitive_cube_add, bpy.ops.mesh.primitive_uv_sphere_add):
        for inside_out in (False, True):
            for which in ((0,), (1, 4)):
                add()
                obj = bpy.context.object
                if inside_out:
                    obj.data.flip_normals()
                wanted = holds(obj.data)
                for face in which:
                    obj.data.polygons[face].flip()
                obj.data.update()
                check(f"{obj.name}, faces {which} turned{', the rest looking in' if inside_out else ''}",
                      lambda: KINDS["its own faces"](obj),
                      lambda mesh: [] if abs(holds(mesh) / wanted - 1.0) < 1e-6 else [f"it holds {holds(mesh):.2f}"])

    # Two cubes, one of them looking in, a face of each turned: each as the most of its own
    bpy.ops.mesh.primitive_cube_add(size=4.0)
    outer = bpy.context.object
    bpy.ops.mesh.primitive_cube_add(size=2.0)
    bpy.context.object.data.flip_normals()
    outer.select_set(True)
    bpy.ops.object.join()
    both = bpy.context.object
    for face in (1, 8):
        both.data.polygons[face].flip()
    both.data.update()
    check("a cube looking in inside another", lambda: KINDS["its own faces"](both),
          lambda mesh: [] if abs(holds(mesh) - 56.0) < 0.1 else [f"they hold {holds(mesh):.2f}, not 56"])

    # A band with one twist can't be wound alike
    points = [(math.cos(t) * (3 + s * math.cos(t / 2)), math.sin(t) * (3 + s * math.cos(t / 2)), s * math.sin(t / 2))
              for t in np.arange(8) * math.pi / 4 for s in (-1, 1)]
    at = lambda i, side: 2 * i + side if i < 8 else 1 - side
    band = bpy.data.meshes.new("band")
    band.from_pydata(points, [], [(at(i, 0), at(i + 1, 0), at(i + 1, 1), at(i, 1)) for i in range(8)])
    obj = bpy.data.objects.new("band", band)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.update()
    same = [tuple(p.vertices) for p in band.polygons]
    check("a twisted band", lambda: KINDS["its own faces"](obj),
          lambda mesh: [] if [tuple(p.vertices) for p in mesh.polygons] == same else ["its faces were turned"])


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


def few():
    def surface(count):
        def wrong_with(mesh):
            wrong = [] if layout.manifold(mesh) else ["three faces at an edge"]
            return wrong + ([] if 0.5 < len(mesh.polygons) / count < 2.0 else [f"{len(mesh.polygons)} faces"])
        return wrong_with

    band = lambda: bpy.ops.mesh.primitive_cylinder_add(vertices=64, radius=1.0, depth=0.1, end_fill_type='NOTHING')
    for name, add in (("a cone", bpy.ops.mesh.primitive_cone_add), ("a torus", bpy.ops.mesh.primitive_torus_add),
                      ("a thin strip", band)):
        add()
        obj = bpy.context.object
        for count in (50, 100):
            for chart, triangles in (("catmull_clark", False), ("bilinear", False), ("loop", True), ("bilinear", True)):
                check(f"{name} in {count} {'triangles' if triangles else 'quads'}, {chart}",
                      lambda: layout.laid_out(obj, count, chart=chart, triangles=triangles)[0], surface(count))

    # A ring with room for two triangles round it: QuadriFlow's own layout; with a few more, one all regular as ever
    bpy.ops.mesh.primitive_torus_add(major_radius=1.0, minor_radius=0.05, major_segments=96, minor_segments=12)
    ring, done = bpy.context.object, {}

    def laid(count):
        mesh, told = layout.laid_out(ring, count, chart="loop", triangles=True)
        done.update(told)
        return mesh

    for count, regular in ((200, False), (400, True)):
        check(f"a thin ring in {count} triangles", lambda: laid(count),
              lambda mesh: surface(count)(mesh) + ([] if done["ring"] == regular else ["a lattice" if done["ring"] else
                                                                                       "no lattice"]))

    # Now and then it says it's done with every corner not a number (seen of a monkey, by chance): the next try is taken
    points_of, asked = layout.points_of, []

    def nowhere(mesh):
        # (the shape's own, twice, then the first try's)
        asked.append(mesh)
        return points_of(mesh) * (math.nan if len(asked) == 3 else 1.0)

    layout.points_of = nowhere
    check("a thin strip, its first layout nowhere", lambda: layout.laid_out(obj, 50)[0], surface(50))
    layout.points_of = points_of

    # A shape it takes in no number of faces
    def refused(*_args):
        raise RuntimeError("Error: QuadriFlow: Remeshing failed")

    held, layout._laid = layout._laid, refused
    refuses("a shape that can't be laid out", obj, lambda: layout.laid_out(obj, 50), "Tile Count")
    layout._laid = held


def refuses(name, obj, lay, words):
    """A shape that can't be done: said in the user's words, these among them, with nothing left behind"""
    before = (len(bpy.data.objects), len(bpy.data.meshes))
    try:
        lay()
        said = "nothing"
    except ValueError as error:
        said = str(error)
    left = (len(bpy.data.objects), len(bpy.data.meshes)) != before
    wrong = words not in said or obj.name not in said or left
    global failed
    failed += wrong
    print(f"TILE SHAPES {name}: {'FAILED: ' if wrong else 'ok, '}{said}{', and it left something' if left else ''}",
          flush=True)


def pinched():
    corners = [(x, y, z) for x in (0, 1) for y in (0, 1) for z in (0, 1)]
    cube = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    sheet = [(0, 4, 6, 2)]
    for name, part, up in (("cubes", cube, 1), ("sheets", sheet, 0)):
        # (its second part's first corner is the first one's last)
        for joined in (False, True):
            parts = bpy.data.meshes.new(name)
            parts.from_pydata(corners + [(x + 1, y + 1, z + up) for x, y, z in corners], [],
                              part + [tuple(8 + c for c in face) for face in part])
            obj = bpy.data.objects.new(name, parts)
            bpy.context.collection.objects.link(obj)
            if joined:
                obj.modifiers.new("Weld", 'WELD')
            bpy.context.view_layer.update()
            own = lambda smooth: tile_object.own_faces(obj, bpy.context.evaluated_depsgraph_get(), smooth=smooth)
            whole = lambda mesh: [] if len(mesh.polygons) == 2 * len(part) else ["faces are missing"]
            what = f"two {name} that {'meet in' if joined else 'only touch by'} a corner, their own faces"
            check(f"{what}, flat", lambda: own(False), whole)
            if joined:
                refuses(f"{what}, smooth", obj, lambda: own(True), "lay it out as quads instead, or turn Smooth off")
            else:
                check(f"{what}, smooth", lambda: own(True), whole)


monkeys()
mirrored()
turned()
merged()
few()
pinched()
print(f"TILE SHAPES FAIL ({failed})" if failed else "TILE SHAPES PASS", flush=True)
sys.exit(1 if failed else 0)
