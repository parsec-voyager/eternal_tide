"""A map exported by tools/export_map.py, scaled in Blender after it was made or not: does the game's drone fly it as
Blender's does? A few seconds, no window:

    Blender -b --python-exit-code 1 --python tools/checks/map_size.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). A tiled
torus, a tree and the Sierpinski, each moved and turned:
- The scene's camera another than the drone's, as in a new file: the flight starts from the drone's all the same. (Until
  25 December 2026 a tree's started from the other, turned as the drone's is.)
- The whole scene made 2.5 times as big, map, drone, camera and distances: it's the same flight, so the same file, but
  for the meters a unit is, and how the scene's places go into the map.
- The map alone made that big: the drone is that many times smaller for it, and nearer.
- A map that's stretched, mirrored or skewed isn't exported, and is named.
Until 25 December 2026 the drone was exported at its size in the scene, whatever the map's: with a map made twice as big
the game's drone was twice too big, and the rest was dropped without a word.
Prints a MAP SIZE line a map, then MAP SIZE PASS; an assertion fails otherwise."""
import contextlib
import importlib
import io
import json
import math
import os
import runpy
import sys
import tempfile

import bpy
from mathutils import Euler, Matrix

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, TOOLS)
import copies_design  # noqa: E402

copies = importlib.import_module("bl_ext.user_default.eternal_return.copies")
SIERPINSKI = os.path.join(TOOLS, os.pardir, os.pardir, "vectors", "maps", "sierpinski.fractal.json")

BIG = 2.5
FAR = 40.0


def placed(at, turn):
    return Matrix.Translation(at) @ Euler(turn).to_matrix().to_4x4()


def new_scene():
    """A drone in an empty scene, off the origin and looking past it"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    bpy.data.objects["Drone"].matrix_world = placed((2.0, -30.0, 9.0), (0.1, 0.0, 0.2))
    settings = bpy.context.scene.control_settings
    settings.auto_scale, settings.auto_scale_max_distance = True, FAR


def make_torus():
    bpy.ops.mesh.primitive_torus_add(major_radius=6.0, minor_radius=2.0, major_segments=12, minor_segments=6)
    assert bpy.ops.er.tile_object('EXEC_DEFAULT', True, tiles=200) == {'FINISHED'}
    obj = bpy.context.object
    # (what a click on it sets: its Max Distance wins over the scene's)
    obj["scaling_config"] = json.dumps({"auto_scale_config": {"auto_scale_max_distance": FAR / 2.0}})
    return obj


def make_tree():
    kind = bpy.data.collections.new("branch")
    bpy.context.scene.collection.children.link(kind)
    body = bpy.data.objects.new("branch", bpy.data.meshes.new("branch"))
    kind.objects.link(body)
    for name, x in (("left", -0.5), ("right", 0.5)):
        empty = bpy.data.objects.new(name, None)
        empty.matrix_world = placed((x, 0.0, 3.0), (0.0, x, 0.0)) @ Matrix.Scale(0.6, 4)
        kind.objects.link(empty)
        # (it goes where its piece does)
        empty.parent = body
    body.data.materials.append(bpy.data.materials.new("bark"))
    copies_design.add_limbs(body, 0.05)
    copies_design.refresh(body)
    return body


def make_sierpinski():
    obj = bpy.data.objects.new("Sierpinski", None)
    bpy.context.scene.collection.objects.link(obj)
    with open(SIERPINSKI) as file:
        copies.set_map(obj, file.read())
    return obj


def default_config(distance):
    """The scene's default config (applied as the drone lets go), with this Max Distance"""
    text = bpy.data.texts.get("default_config") or bpy.data.texts.new("default_config")
    config = json.loads(text.as_string() or "{}")
    config.setdefault("auto_scale_config", {})["auto_scale_max_distance"] = distance
    text.clear()
    text.write(json.dumps(config))


def exported(folder):
    """The open scene's map file, and what the exporter said if it refused"""
    bpy.context.view_layer.update()
    of_copies = copies_design.homes() or copies.copies_objects(bpy.context.scene)
    out = os.path.join(folder, "map.copies.json" if of_copies else "map.json")
    if os.path.exists(out):
        os.remove(out)
    sys.argv = ["blender", "--", out]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            runpy.run_path(os.path.join(TOOLS, "export_map.py"), run_name="__main__")
    except SystemExit as refusal:
        assert not os.path.exists(out)
        return None, str(refusal)
    with open(out) as f:
        return json.load(f), None


def differences(a, b, at=""):
    """Where two files differ: by more than float32's rounding, a number"""
    if isinstance(a, dict) and isinstance(b, dict):
        return [d for key in a.keys() | b.keys() for d in differences(a.get(key), b.get(key), f"{at}.{key}")]
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return [d for i, (x, y) in enumerate(zip(a, b)) for d in differences(x, y, f"{at}[{i}]")]
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return [] if math.isclose(a, b, rel_tol=1.0e-5, abs_tol=1.0e-5) else [f"{at}: {a} and {b}"]
    return [] if a == b else [f"{at}: {a!r} and {b!r}"]


def bigger(obj):
    obj.matrix_world = Matrix.Scale(BIG, 4) @ obj.matrix_world


def all_bigger(obj):
    """The whole scene BIG times as big about its origin: what's as long in it as before is so no more"""
    bigger(obj)
    bigger(bpy.data.objects["Drone"])
    lens = bpy.data.objects["Drone_Camera"].data
    lens.clip_start, lens.clip_end = lens.clip_start * BIG, lens.clip_end * BIG
    bpy.context.scene.control_settings.auto_scale_max_distance *= BIG
    if "scaling_config" in obj:
        config = json.loads(obj["scaling_config"])
        config["auto_scale_config"]["auto_scale_max_distance"] *= BIG
        obj["scaling_config"] = json.dumps(config)
    default_config(FAR * BIG / 4.0)


def check(name, make, folder):
    new_scene()
    default_config(FAR / 4.0)
    obj = make()
    obj.matrix_world = placed((3.0, -2.0, 1.0), (0.4, 0.2, 1.1))
    bpy.context.view_layer.update()
    plain, refusal = exported(folder)
    assert refusal is None, refusal
    start = plain["rig"]["drone_scale"]
    far = plain["scene"]["control_settings"]["auto_scale_max_distance"]
    assert start == 1.0 and far == (FAR / 2.0 if "scaling_config" in obj else FAR), (start, far)

    scene, camera = bpy.context.scene, bpy.context.scene.camera
    scene.camera = other = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    scene.collection.objects.link(other)
    other.matrix_world = placed((7.4, -6.9, 5.0), (1.1, 0.0, 0.8))
    beside, refusal = exported(folder)
    assert refusal is None, refusal
    found = differences(plain, beside)
    assert not found, f"{name}: with another camera in the scene it's flown otherwise: {found[:8]}"
    scene.camera = camera
    bpy.data.objects.remove(other)

    all_bigger(obj)
    big, refusal = exported(folder)
    assert refusal is None, refusal
    assert math.isclose(big["scene"].pop("unit_scale"), BIG * plain["scene"].pop("unit_scale"), rel_tol=1.0e-6)
    # (three rows of a turn and a size, and a place)
    big["configs"]["frame_inverse"] = [[x * BIG for x in row[:3]] + row[3:] for row in big["configs"]["frame_inverse"]]
    found = differences(plain, big)
    assert not found, f"{name}: a scene {BIG} times as big is flown otherwise: {found[:8]}"

    # The map alone, a second time as big
    bigger(obj)
    alone, refusal = exported(folder)
    assert refusal is None, refusal
    assert math.isclose(alone["rig"]["drone_scale"], start / BIG, rel_tol=1.0e-6), alone["rig"]["drone_scale"]

    # Its own scale, then that of what it hangs on: turned there, that skews it
    even, over = obj.matrix_world.copy(), bpy.data.objects.new("over it", None)
    bpy.context.scene.collection.objects.link(over)
    obj.parent, obj.matrix_parent_inverse = over, Matrix.Identity(4)
    for word, own, held in (("stretched", (1.0, 1.0, 3.0), 1.0), ("skewed", (1.0, 1.0, 1.0), 3.0),
                            ("mirrored", (-1.0, 1.0, 1.0), 1.0)):
        obj.matrix_basis, over.scale = even @ Matrix.Diagonal((*own, 1.0)), (1.0, 1.0, held)
        data, refusal = exported(folder)
        assert data is None and word in refusal and obj.name in refusal, f"{name}, {word}: {refusal}"
    print(f"MAP SIZE {name}: the same flight {BIG} times as big; the map alone so, its drone's size is "
          f"{alone['rig']['drone_scale']:g}, not {start:g}")


with tempfile.TemporaryDirectory() as folder:
    check("torus", make_torus, folder)
    check("tree", make_tree, folder)
    check("sierpinski", make_sierpinski, folder)
print("MAP SIZE PASS")
