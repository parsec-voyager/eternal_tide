"""Is a Sierpinski globe's floor the same from either side of an old cut-out's edge, deep down; with its radius changed
by hand, as one made so; and scaled as a whole? No window:

    Blender -b --python-exit-code 1 --python tools/checks/sphere_edge.py [-- <folder for the pictures>]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>; with
--gpu-backend vulkan or opengl on Linux.) The same camera over the same place of the cube's globe, the place the floor is
worked out from 2 units to the one side of the edge and then to the other: the picture may not go by that. Until 27
December 2026 a pixel a hair under the edge was taken for one of the cell past it, with a cut-out less over it: bright
was dim and dim bright all over that side. The game's own check is godot/tests/sphere_edge.gd. Until 29 December 2026 a
changed radius was drawn only once the drone had moved, and a globe scaled small had levels missing far off. With a
folder it keeps the first two pictures there (.npy, linear, the rows from the bottom). Prints SPHERE EDGE PASS or
FAIL."""
import math
import os
import sys
from types import SimpleNamespace

import bpy
import gpu
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402

sphere = hand_flown.module("sphere")

FOLDER = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else None
SIZE = 480, 270
# The world's state and the camera from its place (map units), 2^40 of them a face of the cube, the edge at 2^38 + 2^36
SIDES = {"over": ("40 5000000002 9e3779b97f 10000000000", (-0.5056006110366417, 1.974216200898618, 3.753917472596152)),
         "under": ("40 4ffffffffe 9e3779b97f 10000000000", (2.4032613489414913, 1.7396949570942835, 3.072922765345771))}
CLIP_END = 50000.0
# A pixel is another color past OFF of a channel, and at most FEW of the picture may be; and its least colors
OFF, FEW, COLORS = 0.05, 0.005, 100


def globe(state, rho=1.0, scale=1.0):
    obj = bpy.data.objects.new("Sphere", None)
    bpy.context.scene.collection.objects.link(obj)
    obj[sphere.PROPERTY] = {"rho": rho, "motif": "sierpinski", "auto_resolution": False}
    obj[sphere.STATE] = state
    obj.scale = (scale,) * 3
    return obj


def picture(obj, camera, tilt=0.0):
    """The floor alone, looked straight down at from a camera's place (map units), or tilt degrees up from there"""
    scene, (width, height), scale = bpy.context.scene, SIZE, obj.scale.x
    data, clip_end = scene.drone_rig.camera.data, CLIP_END * scale
    data.clip_start, data.clip_end, data.angle = 0.05 * scale, clip_end, math.radians(120)
    bpy.context.view_layer.update()
    window = scene.drone_rig.camera.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=width, y=height)
    offscreen = gpu.types.GPUOffScreen(width, height, format='RGBA32F')
    with offscreen.bind():
        framebuffer = gpu.state.active_framebuffer_get()
        framebuffer.clear(color=(0.0, 0.0, 0.0, 0.0), depth=1.0)
        view = (Matrix.Translation(scale * Vector(camera)) @ Matrix.Rotation(math.radians(tilt), 4, 'X')).inverted()
        sphere.floor().draw_view(scene, obj, view, window, width, height, clip_end, scale, 1.0)
        pixels = framebuffer.read_color(0, 0, width, height, 4, 0, 'FLOAT')
    pixels.dimensions = width * height * 4
    pixels = np.array(pixels, np.float32).reshape(height, width, 4)
    offscreen.free()
    return pixels


def apart(one, other):
    """The share of the pixels that are another color"""
    return float(np.mean(np.abs(one - other).max(axis=2) > OFF))


# (without a window)
gpu.init()
print("SPHERE EDGE drawn by", gpu.platform.backend_type_get(), gpu.platform.renderer_get(), gpu.platform.version_get())
bpy.ops.wm.read_homefile(use_factory_startup=True)
for obj in list(bpy.data.objects):
    bpy.data.objects.remove(obj)
bpy.ops.er.add_to_scene()
seen = {}
for side, (state, camera) in SIDES.items():
    obj = globe(state)
    seen[side] = picture(obj, camera)
    bpy.data.objects.remove(obj)
if FOLDER is not None:
    os.makedirs(FOLDER, exist_ok=True)
    for side, pixels in seen.items():
        np.save(os.path.join(FOLDER, f"sphere edge {side}.npy"), pixels)
other = apart(seen["over"], seen["under"])
colors = len(np.unique((np.clip(seen["over"][..., :3], 0.0, 1.0) * 255.0).astype(np.uint8).reshape(-1, 3), axis=0))
passed = other <= FEW and colors >= COLORS
print(f"SPHERE EDGE {100 * other:.2f}% of the pixels another color from the other side, {colors} colors")

# The radius changed by hand with the camera low over the globe, against one made so
state, camera = "20 80000 80000 100000", (0.4, 0.3, 2.0)
obj, made = globe(state), globe(state, rho=3.0)
before = picture(obj, camera, 60.0)
obj[sphere.PROPERTY]["rho"] = 3.0
old, new = apart(before, picture(made, camera, 60.0)), apart(picture(obj, camera, 60.0), picture(made, camera, 60.0))
passed &= old > 0.1 and new <= FEW
print(f"SPHERE EDGE the radius changed: {100 * new:.2f}% of the pixels another color than of a globe made so "
      f"({100 * old:.2f}% before)")

# The tiles of a planet on it asked for again too (a made-up planet, whose tiles are the radius they were asked for by)
planet = SimpleNamespace(pyramid=SimpleNamespace(folder="made up"), tiles=SimpleNamespace(view=lambda at, *_: at.rho))
plan, asked = SimpleNamespace(on_planet=True, height=1.0), []
for rho in (1.0, 1.0, 3.0):
    obj[sphere.PROPERTY]["rho"] = rho
    world = sphere.world_of(obj)
    asked.append(sphere.floor().planet_tiles(obj, planet, world, plan, np.zeros(3), np.eye(3), (1, 1), 0.0))
passed &= asked == [1.0, 1.0, 3.0]
print(f"SPHERE EDGE a planet's tiles asked for by radius {asked}, for 1, 1 and 3")

# A globe scaled as a whole, seen from as much nearer or farther
state, camera = "40 a31b6d389e 3392934c9b 10000000000", (0.4, 0.3, 10.0)
for scale in (1e-4, 1e3):
    scaled = apart(picture(globe(state, scale=scale), camera, 70.0), picture(globe(state), camera, 70.0))
    passed &= scaled <= FEW
    print(f"SPHERE EDGE scaled by {scale:g}: {100 * scaled:.2f}% of the pixels another color")
print(f"SPHERE EDGE {'PASS' if passed else 'FAIL'}")
if not passed:
    sys.exit(1)
