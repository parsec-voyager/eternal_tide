"""What tools/export_scene.py writes of an ordinary scene: is everything Blender draws with a surface in it, once, where
Blender draws it? A few seconds, no window:

    Blender -b --python-exit-code 1 --python tools/checks/scene_export.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). Made-up
scenes: an unselectable object, children of a turned and of an unevenly scaled one, a mirrored one; a curve, a text and a
metaball; a collection's copies, mirrored too; copies on a mesh's faces and from geometry nodes; names
that are one in Godot; hidden objects, and a curve and points without a surface.
- Every object that's drawn is an entry of the map file with its triangles, and those that aren't are named.
- A scene with nothing to draw isn't exported, and says why.
- Each entry has one node of its own in the glTF, right under the scene, and it's drawn where the entry's triangles are
  (which the drone flies into and clicks), its faces and their normals turned the way Blender's are, and its triangles'
  too (the game tells by them whether an eye is in it).
- Objects alike share one mesh in the glTF, however each came by it, of places and normals alone; a flat-shaded one
  has one corner a place.
Until 25 December 2026 an unselectable object was solid but not drawn, and everything but meshes was left out without a
word.
Prints SCENE EXPORT PASS; an assertion fails otherwise."""
import contextlib
import io
import json
import math
import os
import runpy
import struct
import sys
import tempfile

import bpy
import numpy as np

EXPORTER = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "export_scene.py")
RED, GREEN = (1.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.0, 1.0)


def new_scene():
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()


def named(name, at, parent=None, **settings):
    """The object just made, given a name, a place and more"""
    obj = bpy.context.object
    obj.name, obj.location, obj.parent = name, at, parent
    for key, value in settings.items():
        setattr(obj, key, value)
    return obj


def cube(name, at, size=1.0, parent=None, **settings):
    bpy.ops.mesh.primitive_cube_add(size=size)
    return named(name, at, parent, **settings)


def kit(name, objects):
    """A collection of these alone, out of view itself"""
    collection = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(collection)
    for obj in objects:
        for other in list(obj.users_collection):
            other.objects.unlink(obj)
        collection.objects.link(obj)
    bpy.context.view_layer.layer_collection.children[name].exclude = True
    return collection


def copy_of(collection, name, at, **settings):
    obj = bpy.data.objects.new(name, None)
    obj.instance_type, obj.instance_collection = 'COLLECTION', collection
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    return named(name, at, **settings)


def scattered(name, at, points, realize_points=False):
    """A cube on each of a mesh's points, by geometry nodes; or (realize_points) the points alone, which nothing draws
    in the game"""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], [])
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    group = bpy.data.node_groups.new(name, 'GeometryNodeTree')
    for way in ('INPUT', 'OUTPUT'):
        group.interface.new_socket("Geometry", in_out=way, socket_type='NodeSocketGeometry')
    nodes, links = group.nodes, group.links
    begins, ends = nodes.new('NodeGroupInput'), nodes.new('NodeGroupOutput')
    to_points = nodes.new('GeometryNodeMeshToPoints')
    links.new(begins.outputs[0], to_points.inputs[0])
    if realize_points:
        links.new(to_points.outputs[0], ends.inputs[0])
    else:
        on_points, shape = nodes.new('GeometryNodeInstanceOnPoints'), nodes.new('GeometryNodeMeshCube')
        links.new(to_points.outputs[0], on_points.inputs['Points'])
        links.new(shape.outputs[0], on_points.inputs['Instance'])
        links.new(on_points.outputs[0], ends.inputs[0])
    obj.modifiers.new(name, 'NODES').node_group = group
    return named(name, at)


def read_glb(path):
    """Each node of a glTF by its name: its triangles and their normals (n x 3 x 3) in Blender's world; and which mesh
    of the file's is each node's, and how many corners it has at how many places"""
    with open(path, "rb") as file:
        data = file.read()
    length = struct.unpack("<I", data[12:16])[0]
    tree, rest = json.loads(data[20:20 + length]), data[28 + length:]
    assert struct.unpack("<I", data[8:12])[0] == len(data), "the file's length isn't what it says"

    def values(number):
        accessor = tree["accessors"][number]
        view = tree["bufferViews"][accessor["bufferView"]]
        kind = {5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
        wide = {"SCALAR": 1, "VEC3": 3}[accessor["type"]]
        found = np.frombuffer(rest, kind, accessor["count"] * wide, view.get("byteOffset", 0))
        return found.reshape(-1, wide)

    found, meshes = {}, {}
    for number in tree["scenes"][0].get("nodes", ()):
        node = tree["nodes"][number]
        assert "children" not in node and node["name"] not in found, node["name"]
        assert not set(node["name"]) & set('.:@/"%'), f"{node['name']}: Godot would call it something else"
        x, y, z, w = node.get("rotation", (0.0, 0.0, 0.0, 1.0))
        turn = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        scale = np.array(node.get("scale", (1.0, 1.0, 1.0)))
        # (glTF's Y is up: Blender's x, y, z are its x, -z, y)
        blender = np.array([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]])
        corners, normals, places = [], [], []
        for part in tree["meshes"][node["mesh"]]["primitives"]:
            assert set(part["attributes"]) == {"POSITION", "NORMAL"}, f"{node['name']}: {sorted(part['attributes'])}"
            places.append(values(part["attributes"]["POSITION"]))
            order = values(part["indices"]).ravel()
            if scale.prod() < 0.0:
                order = order.reshape(-1, 3)[:, ::-1].ravel()
            corners.append(values(part["attributes"]["POSITION"])[order] * scale @ turn.T
                           + node.get("translation", (0.0, 0.0, 0.0)))
            normals.append(values(part["attributes"]["NORMAL"])[order] / scale @ turn.T)
        places = np.concatenate(places)
        meshes[node["name"]] = (node["mesh"], len(places), len(np.unique(places, axis=0)))
        found[node["name"]] = tuple((np.concatenate(each) @ blender.T).reshape(-1, 3, 3) for each in (corners, normals))
    assert len(found) == len(tree.get("nodes", ())), "a node that isn't the scene's own"
    # (Godot names the node over them so, and one of the same name otherwise)
    assert tree["scenes"][0]["name"] not in found
    return found, meshes


def same_triangles(one, other):
    """Whether these are the same triangles, in any order, their corners too"""
    size = max(np.ptp(one.reshape(-1, 3), axis=0).max(), np.abs(one).max())

    def middles(found):
        found = np.round(found.mean(axis=1) / size, 4)
        return found[np.lexsort(found.T)]
    return one.shape == other.shape and np.abs(middles(one) - middles(other)).max() <= 2e-4


def exported(*arguments):
    """The scene exported: the map's file, its triangles by their entry, the glTF's nodes, their meshes and what was
    said"""
    said, before = io.StringIO(), sys.argv
    with tempfile.TemporaryDirectory() as folder:
        try:
            sys.argv = ["blender", "--", folder, "map", *arguments]
            with contextlib.redirect_stdout(said):
                runpy.run_path(EXPORTER, run_name="__main__")
        finally:
            sys.argv = before
        with open(os.path.join(folder, "map.scene.json")) as file:
            data = json.load(file)
        corners = np.fromfile(os.path.join(folder, "map.triangles"), "<f8").reshape(-1, 3, 3)
        nodes, meshes = read_glb(os.path.join(folder, "map.glb"))
    counts = [data["objects"][name]["triangles"] for name in data["order"]]
    assert sum(counts) == len(corners), f"{sum(counts)} triangles in the entries, {len(corners)} in the file"
    by_name = dict(zip(data["order"], np.split(corners, np.cumsum(counts)[:-1])))
    said = [line for line in said.getvalue().splitlines() if "EXPORT" in line]
    return data["objects"], by_name, nodes, meshes, said


def check(expected, missing, boxes, alike=()):
    """The scene's entries are these with so many triangles (None: some), what's left out is named, and each entry is
    drawn where its triangles are; boxes: where some are in Blender, their least and their most corner; alike: groups of
    entries, each group with one mesh, and every other entry with its own"""
    entries, triangles, nodes, meshes, said = exported()
    one = {name: group[0] for group in alike for name in group}
    of = {}
    for name, entry in entries.items():
        if entry["triangles"]:
            mesh, corners, places = meshes[entry["node"]]
            of.setdefault(mesh, set()).add(one.get(name, name))
            assert corners == places or not entry["flat"], f"{name}: {corners} corners at {places} places"
    assert all(len(shared) == 1 for shared in of.values()) and len(of) == len(set().union(*of.values())), \
        f"meshes shared by {of}"
    assert set(entries) == set(expected), f"{sorted(set(entries) ^ set(expected))}"
    for name, count in expected.items():
        assert entries[name]["triangles"] == count or count is None and entries[name]["triangles"] > 0, \
            f"{name}: {entries[name]['triangles']} triangles"
    drawn = {name: nodes.pop(entry["node"]) for name, entry in entries.items() if entry["triangles"]}
    assert all(entry["node"] is None for entry in entries.values() if not entry["triangles"])
    assert not nodes, f"in the glTF alone: {sorted(nodes)}"
    for name, (corners, normals) in drawn.items():
        assert same_triangles(triangles[name], corners), f"{name} is drawn elsewhere than it's hit"
        across = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        # (a pole's triangles in a text's or a ball's mesh can be next to nothing)
        big = np.linalg.norm(across, axis=1) > 1e-6
        along = np.einsum("ij,ikj->ik", across, normals)[big]
        # (a flat-shaded one's faces look the way they're wound, whatever its corners' normals)
        assert entries[name]["flat"] or (along > 0.0).mean() > 0.99, f"{name}: {(along <= 0.0).mean():.0%} of its normals point backward"
        for what, own in (("drawn", corners), ("hit", triangles[name])):
            across = np.cross(own[:, 1] - own[:, 0], own[:, 2] - own[:, 0])
            assert np.einsum("ij,ij->", own[:, 0] - own[0, 0], across) > 0.0, f"{name} is {what} inside out"
    for name, (low, high) in boxes.items():
        found = triangles[name].reshape(-1, 3)
        assert np.allclose((found.min(axis=0), found.max(axis=0)), (low, high), atol=1e-5), \
            f"{name} is from {found.min(axis=0)} to {found.max(axis=0)}"
    named_out = " ".join(line for line in said if "left out" in line)
    for name in missing:
        assert name in named_out, f"{name} is left out without a word: {said}"
    assert missing or not named_out, named_out
    return entries


def nothing_in(*words):
    """The scene isn't exported: no file's left, and these words are in what's said"""
    before = sys.argv
    with tempfile.TemporaryDirectory() as folder:
        try:
            sys.argv = ["blender", "--", folder, "map"]
            runpy.run_path(EXPORTER, run_name="__main__")
        except SystemExit as refusal:
            assert all(word in str(refusal) for word in words) and "Hidden" not in str(refusal), refusal
            assert not os.listdir(folder), os.listdir(folder)
            return
        finally:
            sys.argv = before
    raise AssertionError(f"exported, with nothing to draw: {words}")


# Meshes: which are there, where, and by which name
new_scene()
cube("Backdrop", (5.0, 0.0, 0.0), hide_select=True)
base = cube("Base", (10.0, 0.0, 0.0), 2.0, rotation_euler=(0.0, 0.0, math.radians(90.0)))
child = cube("Child", (5.0, 0.0, 0.0), 1.0, base)
cube("Grand", (0.0, 0.0, 3.0), 0.5, child)
cube("Sheared", (1.0, 0.0, 0.0), 1.0, cube("Long", (0.0, 20.0, 0.0), 1.0, scale=(4.0, 1.0, 1.0)),
     rotation_euler=(0.0, 0.0, math.radians(45.0)))
bpy.ops.mesh.primitive_cone_add()
named("Mirrored", (0.0, 30.0, 0.0), scale=(-1.0, 2.0, 0.5), rotation_euler=(0.3, 0.2, 0.1))
bpy.ops.mesh.primitive_uv_sphere_add()
bpy.ops.object.shade_smooth()
named("Smooth", (0.0, 40.0, 0.0), scale=(1.0, 2.0, 3.0))
for number, name in enumerate(("A.1", "A_1", "Scene", "objects")):
    cube(name, (10.0 * number, 50.0, 0.0))
cube("Out of view", (0.0, 60.0, 0.0)).hide_set(True)
cube("Switched off", (0.0, 60.0, 0.0)).hide_viewport = True
half = math.sqrt(0.5)
entries = check({"Backdrop": 12, "Base": 12, "Child": 12, "Grand": 12, "Long": 12, "Sheared": 12, "Mirrored": 62,
                 "Smooth": 960, "A.1": 12, "A_1": 12, "Scene": 12, "objects": 12}, (),
                {"Child": ((9.5, 4.5, -0.5), (10.5, 5.5, 0.5)), "Grand": ((9.75, 4.75, 2.75), (10.25, 5.25, 3.25)),
                 "Sheared": ((4.0 - 4.0 * half, 20.0 - half, -0.5), (4.0 + 4.0 * half, 20.0 + half, 0.5))},
                # (a sheared one is drawn from its corners in the world)
                (("Backdrop", "Child", "Long", "A.1", "A_1", "Scene", "objects"),))
assert entries["Backdrop"]["flat"] and not entries["Smooth"]["flat"]

# What isn't a mesh, or is a copy
new_scene()
bpy.ops.curve.primitive_bezier_circle_add()
named("Ring", (0.0, 0.0, 0.0)).data.bevel_depth = 0.2
bpy.ops.object.text_add()
named("Words", (10.0, 0.0, 0.0)).data.extrude = 0.1
bpy.ops.object.metaball_add()
named("Blob", (20.0, 0.0, 0.0))
bpy.ops.curve.primitive_bezier_circle_add()
named("Path", (30.0, 0.0, 0.0))
scattered("Scatter", (0.0, 10.0, 0.0), [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (4.0, 0.0, 0.0)])
scattered("Dots", (0.0, 60.0, 0.0), [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0)], realize_points=True)
bpy.ops.mesh.primitive_plane_add()
plane = named("On faces", (0.0, 20.0, 0.0), instance_type='FACES', show_instancer_for_viewport=False)
cube("Copied on", (0.0, 0.0, 0.0), 1.0, plane)
parts = kit("Kit", [cube(f"Part {number}", (3.0 * number, 0.0, 0.0), 1.0, color=RED) for number in range(3)])
copy_of(parts, "Kit copy", (0.0, 30.0, 0.0), scale=(-1.0, 1.0, 2.0), color=GREEN)
copy_of(parts, "Hidden copy", (0.0, 40.0, 0.0)).hide_set(True)
bpy.context.view_layer.update()
entries = check({"Ring": None, "Words": None, "Blob": None, "Scatter": 36, "Dots": 0, "Kit copy": 36,
                 "Copied on": 12, "On faces": 12}, ("Path", "Dots"),
                {"Scatter": ((-0.5, 9.5, -0.5), (4.5, 10.5, 0.5)), "Kit copy": ((-6.5, 29.5, -1.0), (0.5, 30.5, 1.0)),
                 "On faces": ((-0.5, 19.5, -0.5), (0.5, 20.5, 0.5))})
assert np.allclose(entries["Kit copy"]["color"], GREEN), "copies take the color of what makes them, in Blender"

# Copies: of one mesh, or each of its own, alike once their modifiers are done; and those that only look alike
new_scene()
for number, name in enumerate(("Two", "Two more", "Three", "Smooth", "Linked")):
    cube(name, (5.0 * number, 0.0, 0.0), scale=(1.0 + number, 1.0, 1.0))
    bpy.context.object.modifiers.new("Rounded", 'SUBSURF').levels = 3 if name == "Three" else 2
    if name == "Smooth":
        bpy.ops.object.shade_smooth()
bpy.context.object.data = bpy.data.objects["Two"].data
entries = check({"Two": 192, "Two more": 192, "Three": 768, "Smooth": 192, "Linked": 192}, (), {},
                (("Two", "Two more", "Linked"),))
assert entries["Two"]["flat"] and not entries["Smooth"]["flat"]

# Nothing to draw at all: no map, which the game couldn't open, and what there is, named
new_scene()
nothing_in("no object")
cube("Hidden", (0.0, 0.0, 0.0)).hide_set(True)
nothing_in("no object")
bpy.ops.curve.primitive_bezier_circle_add()
named("Path", (30.0, 0.0, 0.0))
bpy.ops.mesh.primitive_circle_add(fill_type='NOTHING')
named("Hoop", (0.0, 0.0, 0.0))
nothing_in("Path (curve)", "Hoop (a mesh without a face)")
print("SCENE EXPORT PASS")
