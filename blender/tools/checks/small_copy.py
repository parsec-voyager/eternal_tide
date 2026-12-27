"""Is the Mandelbrot floor's picture there by a small copy of the set, deep down? No window:

    Blender -b --python-exit-code 1 --python tools/checks/small_copy.py [-- <folder for the pictures>]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>; with
--gpu-backend vulkan or opengl on Linux.) A copy 10^-47.6 of the set's size is drawn from straight over it, at each of
FAR its size: the copy must be there from near by, the sea round it, and from afar the pattern round it. Until 27
December 2026 both were all land, one flat color: an orbit comes back to within 10^-24 of 0 there, and the next offset
from the reference's is under a float32's least. The game's own check is godot/tests/mandelbrot_copies.gd. With a folder
it keeps the pictures there (.npy, linear, the rows from the bottom). Prints a SMALL COPY line a picture, then SMALL COPY
PASS or FAIL."""
import math
import os
import sys
import time
from decimal import Decimal
from fractions import Fraction
from types import SimpleNamespace

import bpy
import gpu
import numpy as np
from mathutils import Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402

mandelbrot = hand_flown.module("mandelbrot")

FOLDER = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else None
SIZE = 480, 270
CENTER = ("-0.00000000000000000000000036941597714206862464333141709869069923671",
          "0.99999999999999999999999615619371184015782794557128345380207067134")
COPY, BITS = 2.5e-48, 400
# How many of the copy's sizes the camera is over it, and the least and most of the picture that's land (its green well
# over its blue, which the shoals' is not)
FAR = {3: (0.05, 0.6), 10000: (0.0, 0.05)}
HEIGHT = 2.0
# The least colors in a picture (the land with its fog alone has some 40), and the longest wait for its orbit (seconds)
COLORS, MOST_WAIT = 500, 60.0
failed = []


def make(units):
    """A floor whose center is the copy's, so many of the plane's units a map unit"""
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    bpy.ops.mesh.primitive_plane_add(size=20000.0)
    obj = bpy.context.active_object
    mandelbrot.Mapping.write_new(obj, 0j, units)
    whole = [round(Fraction(Decimal(text)) * 2 ** BITS) for text in CENTER]
    obj[mandelbrot.CENTER] = " ".join(f"{'-' if part < 0 else ''}{abs(part):#x}" for part in whole) + f" {BITS}"
    obj["auto_resolution"], obj["resolution"] = False, 0.5
    bpy.context.scene[mandelbrot.SCENE_KEY] = obj.name
    rig, wanted = bpy.context.scene.drone_rig, Matrix.Translation((0.0, 0.0, HEIGHT))
    bpy.context.view_layer.update()
    held = rig.drone.matrix_world.inverted() @ rig.camera.matrix_world
    rig.drone.matrix_world = wanted @ held.inverted()
    bpy.context.view_layer.update()
    return obj, wanted


def picture(obj, camera):
    """The floor as a view through a camera's matrix has it, by the reference orbit it settles on"""
    scene, (width, height) = bpy.context.scene, SIZE
    data = scene.drone_rig.camera.data
    data.clip_start, data.clip_end, data.angle = 0.01, 50000.0, math.radians(80)
    window = scene.drone_rig.camera.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=width, y=height)
    context = SimpleNamespace(region=SimpleNamespace(width=width, height=height), region_data=SimpleNamespace(
        view_matrix=camera.inverted(), window_matrix=window, view_perspective='CAMERA'))
    drawing = mandelbrot.floor_for(obj)
    began, since, length = time.monotonic(), time.monotonic(), 0
    while time.monotonic() - began < MOST_WAIT and (not length or time.monotonic() - since < 1.0):
        drawing.last_update = None
        drawing.update(scene, obj, mandelbrot.mapping_of(obj))
        if drawing.reference is not None and drawing.reference.length != length:
            since, length = time.monotonic(), drawing.reference.length
        time.sleep(0.002)
    offscreen = gpu.types.GPUOffScreen(width, height, format='RGBA32F')
    drawing.draw(context, scene, obj, mandelbrot.mapping_of(obj))
    with offscreen.bind():
        framebuffer = gpu.state.active_framebuffer_get()
        framebuffer.clear(color=(0.0, 0.0, 0.0, 0.0), depth=1.0)
        drawing.draw(context, scene, obj, mandelbrot.mapping_of(obj))
        pixels = framebuffer.read_color(0, 0, width, height, 4, 0, 'FLOAT')
    pixels.dimensions = width * height * 4
    pixels = np.array(pixels, np.float32).reshape(height, width, 4)
    offscreen.free()
    return pixels, drawing


# (each line as it's told: what came before a crash is seen)
sys.stdout.reconfigure(line_buffering=True)
# (without a window)
gpu.init()
print("SMALL COPY drawn by", gpu.platform.backend_type_get(), gpu.platform.renderer_get(), gpu.platform.version_get())
bpy.ops.wm.read_homefile(use_factory_startup=True)
for far, (least, most) in FAR.items():
    pixels, drawing = picture(*make(far * COPY / HEIGHT))
    if FOLDER is not None:
        os.makedirs(FOLDER, exist_ok=True)
        np.save(os.path.join(FOLDER, f"small copy {far}.npy"), pixels)
    colors = len(np.unique((np.clip(pixels[..., :3], 0.0, 1.0) * 255.0).astype(np.uint8).reshape(-1, 3), axis=0))
    land = float(np.mean(pixels[..., 1] > 1.7 * pixels[..., 2]))
    right = colors >= COLORS and least <= land <= most
    print(f"SMALL COPY {'ok' if right else 'WRONG'}: from {far} of its size, zoom 1e{drawing.zoom_log10:.1f}, reference "
          f"{drawing.reference.length} long: {colors} colors, {100 * land:.1f}% land")
    if not right:
        failed.append(f"from {far} of its size")
print(f"SMALL COPY {'FAIL: ' + '; '.join(failed) if failed else 'PASS'}")
if failed:
    sys.exit(1)
