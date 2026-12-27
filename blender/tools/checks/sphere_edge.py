"""Is a Sierpinski globe's floor the same from either side of an old cut-out's edge, deep down? No window:

    Blender -b --python-exit-code 1 --python tools/checks/sphere_edge.py [-- <folder for the pictures>]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>; with
--gpu-backend vulkan or opengl on Linux.) The same camera over the same place of the cube's globe, the place the floor is
worked out from 2 units to the one side of the edge and then to the other: the picture may not go by that. Until 27
December 2026 a pixel a hair under the edge was taken for one of the cell past it, with a cut-out less over it: bright
was dim and dim bright all over that side. The game's own check is godot/tests/sphere_edge.gd. With a folder it keeps the
pictures there (.npy, linear, the rows from the bottom). Prints SPHERE EDGE PASS or FAIL."""
import math
import os
import sys

import bpy
import gpu
import numpy as np
from mathutils import Matrix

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


def picture(state, camera):
    """The floor alone, looked straight down at from a camera's place"""
    scene, (width, height) = bpy.context.scene, SIZE
    obj = bpy.data.objects.new("Sphere", None)
    scene.collection.objects.link(obj)
    obj[sphere.PROPERTY] = {"rho": 1.0, "motif": "sierpinski", "auto_resolution": False}
    obj[sphere.STATE] = state
    data = scene.drone_rig.camera.data
    data.clip_start, data.clip_end, data.angle = 0.05, CLIP_END, math.radians(120)
    bpy.context.view_layer.update()
    window = scene.drone_rig.camera.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=width, y=height)
    offscreen = gpu.types.GPUOffScreen(width, height, format='RGBA32F')
    with offscreen.bind():
        framebuffer = gpu.state.active_framebuffer_get()
        framebuffer.clear(color=(0.0, 0.0, 0.0, 0.0), depth=1.0)
        view = Matrix.Translation(camera).inverted()
        sphere.floor().draw_view(scene, obj, view, window, width, height, CLIP_END, 1.0, 1.0)
        pixels = framebuffer.read_color(0, 0, width, height, 4, 0, 'FLOAT')
    pixels.dimensions = width * height * 4
    pixels = np.array(pixels, np.float32).reshape(height, width, 4)
    offscreen.free()
    bpy.data.objects.remove(obj)
    return pixels


# (without a window)
gpu.init()
print("SPHERE EDGE drawn by", gpu.platform.backend_type_get(), gpu.platform.renderer_get(), gpu.platform.version_get())
bpy.ops.wm.read_homefile(use_factory_startup=True)
for obj in list(bpy.data.objects):
    bpy.data.objects.remove(obj)
bpy.ops.er.add_to_scene()
seen = {side: picture(*place) for side, place in SIDES.items()}
if FOLDER is not None:
    os.makedirs(FOLDER, exist_ok=True)
    for side, pixels in seen.items():
        np.save(os.path.join(FOLDER, f"sphere edge {side}.npy"), pixels)
other = float(np.mean(np.abs(seen["over"] - seen["under"]).max(axis=2) > OFF))
colors = len(np.unique((np.clip(seen["over"][..., :3], 0.0, 1.0) * 255.0).astype(np.uint8).reshape(-1, 3), axis=0))
passed = other <= FEW and colors >= COLORS
print(f"SPHERE EDGE {'PASS' if passed else 'FAIL'}: {100 * other:.2f}% of the pixels another color from the other side, "
      f"{colors} colors")
if not passed:
    sys.exit(1)
