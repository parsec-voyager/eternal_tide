"""The curved maps among the tests' (vectors/maps/): made-up shapes, tiled by the Blender add-on's own Tile Selected Object,
so that a machine without the author's maps (GitHub's, a contributor's) still flies a floor that bends, with corners
where three, five or more faces meet, hollows, and seams (tools/regress.sh's `public`).

    torus_cells       a torus's own flat faces, the strapwork floor, frames (in the place of torus_strapwork)
    torus_penrose     a smooth torus in Penrose rhombs, their frames (of the Darb-i Imam torus)
    knobs             a smooth body with three arms, of four-sided faces, corners of 3 and 5 (of the knot, the monkey)
    knobs_triangles   the same in triangles, corners of 4 to 9 (of the monkey in triangles)

And two for one test alone (godot/tests/, floor_by_a_tip), without their frames:

    tip_strapwork     a smooth cone of 13 sides, 26 faces meeting at its tip, the strapwork floor
    tip_penrose       the same in Penrose rhombs

And one for another (by_a_pole), without its frames too:

    pole_strapwork    a smooth sphere in squares, 24 triangles meeting at each pole, the strapwork floor

    python3.13 tools/curved_maps.py [out folder, vectors/maps; the tests' too then]

No Blender but its Python package: pip install bpy==5.2.0 PySDL2, and the core's wheel (blender/tools/fetch_wheels.sh
puts it in blender/eternal_tide/wheels/). The sky, the fog and the clip are flat Penrose's.
"""

import json
import os
import runpy
import sys
import tempfile

import bpy
import bmesh  # (bpy brings it)
from mathutils import Matrix, Vector

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def fresh_scene():
    """An empty scene with the drone in it"""
    # (not read_factory_settings(): it deletes the add-ons' libraries, blender/AGENTS.md)
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    import eternal_tide
    if not hasattr(bpy.types.Scene, "control_settings"):
        eternal_tide.register()
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    bpy.context.scene.drone_physics.gravity = 0.0


def aim(place, at):
    """The drone put with its camera at place, looking at at"""
    drone, camera = bpy.data.objects["Drone"], bpy.data.objects["Drone_Camera"]
    bpy.context.view_layer.update()
    held = drone.matrix_world.inverted() @ camera.matrix_world
    turn = (Vector(at) - Vector(place)).to_track_quat("-Z", "Y").to_matrix().to_4x4()
    drone.matrix_world = Matrix.Translation(place) @ turn @ held.inverted()


def torus(around, over):
    bpy.ops.mesh.primitive_torus_add(major_radius=60.0, minor_radius=20.0, major_segments=around, minor_segments=over)


def knobs(triangles):
    """A cube of 3 by 3 faces a side, an arm of two steps out of the middle of three of them, each of its own length"""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=40.0)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=2, use_grid_fill=True)
    for way, length in (((1, 0, 0), 40.0), ((0, -1, 0), 30.0), ((0, 0, 1), 20.0)):
        way = Vector(way)
        face = min(bm.faces, key=lambda f: (f.calc_center_median() - 20.0 * way).length)
        for _step in range(2):
            face = bmesh.ops.extrude_discrete_faces(bm, faces=[face])["faces"][0]
            bmesh.ops.translate(bm, verts=face.verts[:], vec=way * length / 2)
    if triangles:
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
    mesh = bpy.data.meshes.new("Knobs")
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new("Knobs", mesh)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)


def cone():
    bpy.ops.mesh.primitive_cone_add(vertices=13, radius1=40.0, depth=80.0)


def sphere():
    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=6, radius=40.0)


# Each map: its shape, the button's choices, and where the drone starts, looking at what
MAPS = {
    "torus_cells": (lambda: torus(24, 12), {"smooth": False, "floor": "strapwork"}, (0, -160, 60), (0, -60, 8.8)),
    "torus_penrose": (lambda: torus(16, 8), {"smooth": True, "floor": "penrose"}, (0, -160, 60), (0, -60, 8.8)),
    "knobs": (lambda: knobs(False), {"smooth": True, "floor": "strapwork"}, (70, -150, 60), (0, 0, 0)),
    "knobs_triangles": (lambda: knobs(True), {"smooth": True, "floor": "strapwork"}, (70, -150, 60), (0, 0, 0)),
}
TESTS = {
    "tip_strapwork": (cone, {"smooth": True, "floor": "strapwork"}, (0, -160, 80), (0, 0, 20)),
    "tip_penrose": (cone, {"smooth": True, "floor": "penrose"}, (0, -160, 80), (0, 0, 20)),
    "pole_strapwork": (sphere, {"smooth": True, "floor": "strapwork"}, (0.04, 0.03, 160), (0.04, 0.03, 0)),
}


def main():
    addon = os.path.join(REPO, "blender")
    own = [os.path.join(REPO, "vectors", "maps"), os.path.join(REPO, "godot", "tests")]
    folders = [sys.argv[1]] * 2 if len(sys.argv) > 1 else own
    out, tests = map(os.path.abspath, folders)
    sys.path.insert(0, addon)
    with open(os.path.join(REPO, "vectors", "maps", "plane_penrose_frames.json")) as f:
        plane = json.load(f)
    with tempfile.TemporaryDirectory() as folder:
        for name, (shape, choices, place, at) in (MAPS | TESTS).items():
            fresh_scene()
            aim(place, at)
            shape()
            bpy.ops.er.tile_object(layout_kind="FACES", **choices)
            bpy.context.active_object.name = name
            blend = os.path.join(folder, name + ".blend")
            bpy.ops.wm.save_as_mainfile(filepath=blend)
            bpy.ops.wm.open_mainfile(filepath=blend)
            file = os.path.join(tests if name in TESTS else out, name + ".json")
            sys.argv = ["export_map.py", "--", file]
            runpy.run_path(os.path.join(addon, "tools", "export_map.py"), run_name="__main__")
            with open(file) as f:
                made = json.load(f)
            made["sky"], made["rig"]["clip"] = plane["sky"], plane["rig"]["clip"]
            if name in TESTS:
                del made["frames"]
            with open(file, "w") as f:
                json.dump(made, f)


if __name__ == "__main__":
    main()
