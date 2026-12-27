"""A Blender scene of objects (not a surface map) exported for a host without Python (the Rust engine's Godot host):
what's in view that has a surface, as glTF (meshes, curves, text and metaballs, modifiers and geometry nodes applied and
frozen; collection instances, scattered objects and other copies with the object that makes them; no materials: the
host colors them), and beside it one JSON file: each object's place (world units, f64: the host draws every object about
the camera, so a tiny one stays steady beside one 10^15 times its size) and size, whether it's flat-shaded (every face;
the host then shades its faces flat itself, so the coarser levels of detail it makes keep the facets), the colors (each object's own Object
color, which the scene keeps; one without, Blender's default white, takes the palette's color for its size's power of
two, cycling as the drone flies through the scales: the strapwork maps' paints), each object's scaling config and
scaling target (a click applies the one and selects the other, as the add-on does), its node in the glTF, the
background, where the camera starts and the scene's flight (tools/export_common.py), and a file of every triangle in
world units (f64: the nearest geometry, auto scale's and gravity's, is found among them), each object's in turn (order,
and each object's count of them).
    Blender -b <scene.blend> --python tools/export_scene.py -- <folder> [<name>] [--start x,y,z --look x,y,z]
        [--drone-scale s] [--auto-scale]
Writes <name>.scene.json, <name>.glb and <name>.triangles in the folder (the name: the file's, by default). The drone's
rig (its Drone and camera and what hangs on them) and hidden objects are left out, and so is what has no surface, which
it names (a curve without thickness, hair, points, volumes, Grease Pencil). A scene with nothing left to draw isn't
exported, and neither is one without a drone's camera, unless --start and --look say where to begin. --start and --look (world units)
start the drone there looking at that point, in place of where the scene's camera is, the object whose origin is
nearest that point selected (auto scale measures to it); without them, what the add-on's flight would start with (the
scene's Selected Object, else the active object). --drone-scale: the drone's size at the start (world units a
drone meter) in place of the scene's: bigger flies faster (auto scale keeps it in step from there). --auto-scale:
auto scale on from the start (a scene saved with it off, turned on in flight).
"""

import hashlib
import json
import math
import os
import struct
import sys

import bpy
import mathutils
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import export_common  # noqa: E402

# The strapwork maps' paints (gold, blue, violet, red, green): the color by its size's power of two of an object with
# no Object color of its own
PALETTE = [[1.0, 0.645, 0.033, 1.0], [0.02, 0.515, 1.0, 1.0], [0.656, 0.02, 1.0, 1.0], [1.0, 0.136, 0.02, 1.0],
           [0.084, 1.0, 0.02, 1.0]]
OUTLINE = [0.0, 0.0, 0.0, 1.0]
BACKGROUND = [0.0, 0.0, 0.0, 1.0]



def scene_look(scene):
    """How the scene's objects are lit as its file shows them, for a host to light them alike: the Rendered look's
    MatCap (tools/fog_look.py: basic_bright's diffuse layer, with the sun's term the host adds from the sky) for a
    scene with the fog; else the MatCap of the file's biggest Solid view that's lit by one, with its specular layer
    if the view has Specular Highlights; None for a scene whose view is lit another way (the host's own light)."""
    if "fog_color" in scene:
        return {"matcap": "basic_bright", "specular": False}
    views = [(area.width * area.height, space.shading) for screen in bpy.data.screens for area in screen.areas
             if area.type == 'VIEW_3D' for space in area.spaces if space.type == 'VIEW_3D']
    for _size, shading in sorted(views, key=lambda v: -v[0]):
        if shading.type == 'SOLID':
            if shading.light != 'MATCAP':
                return None
            return {"matcap": os.path.splitext(shading.studio_light)[0], "specular": bool(shading.show_specular_highlight)}
    return None

def object_color(obj, level):
    """The host's color for an object (sRGB, as Godot's materials take it): its Object color (linear in Blender), or
    for one left at Blender's default white, the palette's for its size's power of two"""
    color = list(obj.color)
    if color[:3] == [1.0, 1.0, 1.0]:
        return PALETTE[level % len(PALETTE)]
    srgb = lambda x: 12.92 * x if x <= 0.0031308 else 1.055 * x ** (1.0 / 2.4) - 0.055
    return [srgb(max(0.0, min(1.0, x))) for x in color[:3]] + [color[3]]


def rig_objects(scene):
    """The drone's rig: its Drone and camera, and everything parented under them"""
    rig = scene.drone_rig
    out, todo = set(), [o for o in (rig.drone, rig.camera) if o is not None]
    while todo:
        o = todo.pop()
        if o not in out:
            out.add(o)
            todo.extend(o.children)
    return out


# Kinds of object whose surface comes as a mesh, a copy that they make; and those that draw nothing of their own
MADE_MESHES = {"CURVE", "FONT", "SURFACE", "META"}
NOTHING_DRAWN = {"EMPTY", "CAMERA", "LIGHT", "LIGHT_PROBE", "ARMATURE", "LATTICE", "SPEAKER"}


class Shape:
    """A mesh as Blender has worked it out, as arrays: its corners (n x 3, its own units, float64), its triangles (m x
    3, corners) and their normals (m x 3 x 3), and whether every face is flat-shaded"""

    def __init__(self, evaluated):
        mesh = evaluated.to_mesh()
        mesh.calc_loop_triangles()
        count = len(mesh.loop_triangles)
        corners, triangles, loops = (np.empty(3 * len(mesh.vertices), dtype=np.float32),
                                     np.empty(3 * count, dtype=np.int32), np.empty(3 * count, dtype=np.int32))
        normals, smooth = np.empty(3 * len(mesh.loops), dtype=np.float32), np.empty(len(mesh.polygons), dtype=bool)
        mesh.vertices.foreach_get("co", corners)
        mesh.loop_triangles.foreach_get("vertices", triangles)
        mesh.loop_triangles.foreach_get("loops", loops)
        mesh.corner_normals.foreach_get("vector", normals)
        mesh.polygons.foreach_get("use_smooth", smooth)
        self.corners = corners.reshape(-1, 3).astype(np.float64)
        self.triangles = triangles.reshape(-1, 3)
        self.normals = normals.reshape(-1, 3)[loops].reshape(-1, 3, 3).astype(np.float64)
        self.flat = len(smooth) > 0 and not smooth.any()
        evaluated.to_mesh_clear()
        # (what tells it from another: objects of one mesh, or of meshes alike to the last bit, share one in the glTF)
        self.key = hashlib.sha256(b"".join(a.tobytes() for a in (corners, triangles, loops, normals, smooth))).digest()


class Drawn:
    """Something in view: a Shape, its place (a 4 x 4 matrix), and whether it's an object's own mesh, no copy"""

    def __init__(self, shape, matrix, own):
        self.shape, self.matrix, self.own = shape, np.array(matrix, dtype=np.float64), own

    def corners(self):
        """The corners in the world, float64 (the matrix is Blender's float32)"""
        return self.shape.corners @ self.matrix[:3, :3].T + self.matrix[:3, 3]

    def mirrored(self):
        return np.linalg.det(self.matrix[:3, :3]) < 0.0

    def faces(self):
        """Its triangles, over its corners: counterclockwise as they're seen, a mirrored one's too"""
        return self.shape.triangles[:, ::-1] if self.mirrored() else self.shape.triangles


def in_view(scene, depsgraph):
    """What Blender draws of the scene, by the object that it's drawn for, in the scene's order: [(object, [Drawn])],
    the rig left out. A collection instance's, geometry nodes' or a parent's copies are drawn for the object that makes
    them: a click in Blender selects it, and they take its color. And what's left out, having no surface: names, with
    their kind."""
    rig, shapes, found, without = rig_objects(scene), {}, {}, {}
    for instance in depsgraph.object_instances:
        source = instance.object
        holder = (instance.parent if instance.is_instance else source).original
        if not instance.show_self or holder in rig:
            continue
        if source.type != "MESH":
            if source.type in MADE_MESHES:
                found.setdefault(holder, [])
            elif source.type not in NOTHING_DRAWN:
                without[holder] = source.type
            continue
        key = source.data.as_pointer()
        if key not in shapes:
            shapes[key] = Shape(source)
        found.setdefault(holder, []).append(Drawn(shapes[key], instance.matrix_world, not instance.is_instance))
    objects = []
    for o in scene.objects:
        if o not in found:
            continue
        drawn = [d for d in found[o] if len(d.shape.triangles)]
        # (a mesh without a face can still be what a click selects, a scaling_target)
        if drawn or o.type == "MESH":
            objects.append((o, drawn))
        elif o.type != "META":
            # (metaballs that melt together are all drawn by the first of them)
            without.setdefault(o, o.type)
    return objects, [f"{o.name} ({kind.replace('_', ' ').lower()})" for o, kind in without.items()]


def as_it_is(drawn, evaluated):
    """Whether the object is drawn by its own mesh alone, in a place that a glTF node can have (a turn and a scale along
    its own axes; a turned child of an unevenly scaled parent is sheared)"""
    if len(drawn) != 1 or not drawn[0].own:
        return False
    _place, turn, scale = evaluated.matrix_world.decompose()
    linear = drawn[0].matrix[:3, :3]
    return np.abs(np.array(turn.to_matrix()) * np.array(scale) - linear).max() <= 1e-5 * np.abs(linear).max()


def joined(drawn, origin):
    """One mesh of all these, in the world's axes and units about the origin"""
    corners, triangles, normals, count = [], [], [], 0
    for d in drawn:
        linear, turned = d.matrix[:3, :3], d.shape.normals
        # (normals turn by the cofactors, which a copy flattened to nothing along an axis has too)
        cofactors = np.stack([np.cross(linear[:, 1], linear[:, 2]), np.cross(linear[:, 2], linear[:, 0]),
                              np.cross(linear[:, 0], linear[:, 1])], axis=1)
        turned = turned @ cofactors.T
        if d.mirrored():
            turned = -turned[:, ::-1]
        length = np.linalg.norm(turned, axis=2, keepdims=True)
        normals.append(np.where(length > 0.0, turned / np.where(length > 0.0, length, 1.0), (0.0, 0.0, 1.0)))
        corners.append(d.corners() - origin)
        triangles.append(d.faces() + count)
        count += len(d.shape.corners)
    corners, triangles, normals = (np.concatenate(found) for found in (corners, triangles, normals))
    mesh = bpy.data.meshes.new("joined")
    mesh.vertices.add(len(corners))
    mesh.vertices.foreach_set("co", corners.astype(np.float32).ravel())
    mesh.loops.add(triangles.size)
    mesh.loops.foreach_set("vertex_index", triangles.astype(np.int32).ravel())
    mesh.polygons.add(len(triangles))
    mesh.polygons.foreach_set("loop_start", np.arange(0, triangles.size, 3, dtype=np.int32))
    mesh.update(calc_edges=True)
    mesh.attributes.new("custom_normal", "FLOAT_VECTOR", "CORNER").data.foreach_set(
        "vector", normals.astype(np.float32).ravel())
    return mesh


def node_names(names):
    """A name of its own for each object's glTF node: the object's, with _ for what a node's name can't have in Godot,
    and a number if another's is the same then. (A game from before the map's file said an object's node, on 25 December
    2026, looks for the name without the number.)"""
    out, taken = [], set()
    for name in names:
        plain = node = "".join("_" if c in '.:@/"%' else c for c in name)
        k = 2
        while node in taken:
            node, k = f"{plain}_{k}", k + 1
        taken.add(node)
        out.append(node)
    return out


def shared_corners(mesh):
    """A flat-shaded mesh as if it were smooth: a glTF's corner has one normal, so each flat triangle had three of its
    own, five times as many as there are, for the game to read, keep and draw. It's told that the object is flat ("flat"
    in the map's file), and works out each face's own way by itself. (One that's another object's too: done already.)"""
    mesh.shade_smooth()
    for name in ("sharp_edge", "sharp_face", "custom_normal"):
        if name in mesh.attributes:
            mesh.attributes.remove(mesh.attributes[name])


def write_glb(path, nodes):
    """The glTF of these (a node's name, its mesh, its matrix): each a node of its own right under the scene, whatever
    was parented to what"""
    layer = bpy.context.view_layer
    collection = bpy.data.collections.new("exported")
    bpy.context.scene.collection.children.link(collection)
    named = {}
    for name, mesh, matrix in nodes:
        obj = bpy.data.objects.new("exported", mesh)
        collection.objects.link(obj)
        obj.matrix_world = matrix
        named[obj.name] = name
    selected, active = [o for o in layer.objects if o.select_get()], layer.objects.active
    for o in layer.objects:
        o.select_set(o.name in named)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                              export_materials="NONE", export_yup=True, export_cameras=False, export_lights=False,
                              export_animations=False, export_texcoords=False, export_vertex_color="NONE",
                              export_morph=False, export_skins=False)
    # (a mesh may be several objects')
    meshes = {obj.data for obj in collection.objects}
    for obj in list(collection.objects):
        bpy.data.objects.remove(obj)
    for mesh in meshes:
        bpy.data.meshes.remove(mesh)
    bpy.data.collections.remove(collection)
    for o in selected:
        o.select_set(True)
    layer.objects.active = active

    # The nodes named (in Blender the names are taken, by the objects themselves), and the scene as none of them is:
    # Godot names the node over them by it, and another of that name would be renamed. Then each one looked for.
    with open(path, "rb") as f:
        data = f.read()
    length = struct.unpack("<I", data[12:16])[0]
    tree, rest = json.loads(data[20:20 + length]), data[20 + length:]
    top = tree["scenes"][0]
    for node in tree.get("nodes", []):
        node["name"] = named.get(node["name"], node["name"])
    title = "objects"
    while title in named.values():
        title += "_"
    top["name"] = title
    drawn = sorted(node["name"] for node in tree.get("nodes", []) if "mesh" in node)
    if drawn != sorted(named.values()) or len(top.get("nodes", [])) != len(named):
        raise SystemExit(f"{path}: {len(drawn)} objects in it, not the scene's {len(named)}")
    text = json.dumps(tree, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 20 + len(text) + len(rest)) + struct.pack("<I4s", len(text), b"JSON"))
        f.write(text + rest)


def main():
    arguments = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    point = lambda flag: (mathutils.Vector([float(c) for c in arguments[arguments.index(flag) + 1].split(",")])
                          if flag in arguments else None)
    start, look = point("--start"), point("--look")
    drone_scale = float(arguments[arguments.index("--drone-scale") + 1]) if "--drone-scale" in arguments else None
    auto_scale = "--auto-scale" in arguments
    arguments = [a for i, a in enumerate(arguments) if not a.startswith("--") and (i == 0 or not arguments[i - 1].startswith("--"))]
    folder = arguments[0]
    name = arguments[1] if len(arguments) > 1 else os.path.splitext(os.path.basename(bpy.data.filepath))[0]
    scene = bpy.context.scene
    camera = scene.drone_rig.camera
    if camera is None and (start is None or look is None):
        # (written without one, the game couldn't open it, and nothing here said so)
        raise SystemExit(f"{name}: no drone camera in the scene, so no place to start from: Add Drone puts one there, or "
                         "give --start and --look")
    depsgraph = bpy.context.evaluated_depsgraph_get()
    objects, without = in_view(scene, depsgraph)
    if not any(drawn for _o, drawn in objects):
        # (written, it's a map that the game can't open)
        without += [f"{o.name} (a mesh without a face)" for o, _drawn in objects]
        raise SystemExit(f"{name}: not exported, with nothing in it to draw: " + (
            f"what's in view has no surface: {', '.join(without)}" if without else
            "no object is in view but the drone's own"))
    entries, triangles, made, by_name = {}, [], [], {}
    for o, drawn in objects:
        evaluated = o.evaluated_get(depsgraph)
        world = evaluated.matrix_world
        corners = [(d.corners(), d.faces()) for d in drawn]
        if not drawn or as_it_is(drawn, evaluated):
            size = max(evaluated.dimensions)
            mesh, place = None, world.copy()
        else:
            low = np.min([c[t.ravel()].min(axis=0) for c, t in corners], axis=0)
            high = np.max([c[t.ravel()].max(axis=0) for c, t in corners], axis=0)
            size = float((high - low).max())
            mesh, place = joined(drawn, world.translation), mathutils.Matrix.Translation(world.translation)
        # (an object linked from another file can have a name that one of this file's has too)
        entry = o.name if o.name not in entries else o.name_full
        by_name[entry] = o
        if drawn:
            made.append((entry, evaluated, mesh, place, None if mesh else drawn[0].shape.key))
        triangles += [c[t].reshape(-1, 9) for c, t in corners]
        level = round(math.log2(size)) if size > 0.0 else 0
        # Its scaling config (applied when a click selects it), and the object a click on it selects instead (the
        # add-on's "scaling_target")
        target = o.get("scaling_target")
        entries[entry] = {"location": list(world.translation), "rotation": list(world.to_quaternion()), "size": size,
                          "level": level, "color": object_color(o, level),
                          "triangles": sum(len(t) for _c, t in corners), "node": None,
                          "flat": bool(drawn) and all(d.shape.flat for d in drawn),
                          "config": export_common.config_json(o.get("scaling_config")),
                          "target": target.name if isinstance(target, bpy.types.Object) else None}
    names = node_names(entry for entry, *_shown in made)
    for node, (entry, *_shown) in zip(names, made):
        entries[entry]["node"] = node
    glb = os.path.join(folder, name + ".glb")
    nodes, own = [], {}
    for node, (entry, evaluated, mesh, place, key) in zip(names, made):
        # Objects whose meshes are alike share one: the game reads, keeps and simplifies it once
        mesh = mesh or own.get(key)
        if mesh is None:
            mesh = own[key] = bpy.data.meshes.new_from_object(evaluated, depsgraph=depsgraph)
        nodes.append((node, mesh, place))
        if entries[entry]["flat"]:
            shared_corners(mesh)
    write_glb(glb, nodes)
    # Kept as it is by Godot (the host reads the file itself, GltfDocument at run time): imported, an exported app (the
    # Quest's APK) carries only Godot's own scene made of it, not the file, and the map loads without its objects
    with open(glb + ".import", "w") as f:
        f.write('[remap]\n\nimporter="keep"\n')
    count = sum(len(t) for t in triangles)
    with open(os.path.join(folder, name + ".triangles"), "wb") as f:
        for t in triangles:
            f.write(t.astype("<f8").tobytes())
    # The object selected at the start, its scaling config applied first, as the add-on does on a click: with --look
    # the one nearest what the drone looks at, else what the add-on's flight would start with (the scene's Selected
    # Object setting, else the active object)
    chosen = None
    if start is not None and look is not None:
        near = lambda n: ((mathutils.Vector(entries[n]["location"]) - look).length, -entries[n]["size"])
        chosen = min(by_name, key=near, default=None)
    else:
        active = bpy.context.view_layer.objects.active
        chosen = scene.control_settings.selected_obj or (active.name if active is not None else None)
        chosen = chosen if chosen in by_name else None
    if chosen is not None:
        export_common.apply_scaling_config(by_name[chosen])
    data = {
        "format": 1,
        "kind": "scene",
        "name": name,
        "glb": name + ".glb",
        "triangles": name + ".triangles",
        "objects": entries,
        # The objects in the order their triangles are in the triangles' file
        "order": list(entries),
        "colors": {"outline": OUTLINE, "background": BACKGROUND},
        "look": scene_look(scene),
        "camera": None if camera is None else list(camera.matrix_world.translation),
        "scene": export_common.scene_settings(),
        "rig": export_common.rig(mathutils.Matrix.Identity(4)),
        "configs": export_common.configs(mathutils.Matrix.Identity(4)),
        "sky": export_common.sky(mathutils.Matrix.Identity(4)),
        "selected": chosen,
    }
    if start is not None and look is not None:
        data["camera"] = list(start)
        data["rig"]["camera_rotation"] = list((look - start).to_track_quat("-Z", "Y"))
    if drone_scale is not None:
        data["rig"]["drone_scale"] = drone_scale
    if auto_scale:
        data["scene"]["control_settings"]["auto_scale"] = True
    with open(os.path.join(folder, name + ".scene.json"), "w") as f:
        json.dump(data, f)
    print(f"EXPORT {name}: {len(objects)} objects, {count} triangles, {os.path.getsize(glb)} bytes of glTF")
    if without:
        print(f"EXPORT {name}: left out, with no surface to draw: {', '.join(without)}")


main()
