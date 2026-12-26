"""Are a sphere map's floor and the Mandelbrot floor there from under them too, and does a drone that selects one there
stay on its side of it? 10 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/under_floor.py [-- <folder for the pictures>]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>; with
--gpu-backend vulkan or opengl on Linux.) On both of the sphere's layouts and on the Mandelbrot floor:
- drawn: from under the floor, a camera that's the mirror image of one over it sees that one's picture in a mirror (the
  spheres 2^30 map units big here, so they have no curve to tell), at the view's resolution and at a lower one;
- clicked: a click toward the floor selects it from either side, and one away from it doesn't, but from inside a sphere,
  which is all around;
- crossed: stop at surface has a step through the floor from either side;
- flown by the real Fly operator (hand_flown.py): a dive at the floor from under it stays there, and goes through as many
  loops as one from over it; and a drone that flew through it with nothing selected isn't moved as it's selected again.
Until 26 December 2026 neither floor was drawn from under it, nor selected by a click there. The game's own check is
godot/tests/under_floor.gd. With a folder it keeps the pictures there (.npy, linear, the rows from the bottom). Prints an
UNDER FLOOR line a case, then UNDER FLOOR PASS or FAIL."""
import json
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

designs, mandelbrot, physics, sphere, tiling = (
    hand_flown.module(name) for name in ("designs", "mandelbrot", "physics", "sphere", "tiling"))

FOLDER = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else None
SIZE = 480, 270
# A pixel is another color past OFF of a channel, and such pixels are at most FEW of a picture beside its mirror image.
# (By the set's edge float32's rounding decides a pixel's color: a camera over the floor moved by a millionth of a unit
# changes 0.07% of its picture, 0.19% at half the resolution, where each is spread over its neighbors. The mirror image
# is that far off too: 0.13% to 0.21% there, by OpenGL, Vulkan and Metal. The spheres' is the same to the pixel.)
OFF, FEW = 0.02, 0.005
# How a view looks at the floor: from a height (world units), so far down from level (degrees)
HEIGHT, DOWN = 2.0, 35.0
SPHERES = {"cube": "30 40000000 -39e9e2ff -20cc1412", "icosahedron": "ico 30 3 5 9 4368c8e 21b3e1c9 1a1591a9"}
# The sticks' axes and how long the drone dives at the floor (frames)
THROTTLE, FRAMES = 0, 240
failed = []


def check(case, passed, told):
    print(f"UNDER FLOOR {'ok' if passed else 'WRONG'}: {case}: {told}")
    if not passed:
        failed.append(case)


# ----- the maps -----

def fresh_scene():
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = 60, 1.0
    scene.frame_start, scene.frame_end = 1, 10000
    return scene


def make_sphere(state):
    obj = bpy.data.objects.new("Sphere", None)
    bpy.context.scene.collection.objects.link(obj)
    obj[sphere.PROPERTY] = {"rho": 1.0, "motif": "sierpinski", "auto_resolution": False}
    obj[sphere.STATE] = state
    bpy.context.view_layer.update()
    return obj, Vector(sphere.normal_of(sphere.world_of(obj)))


def make_mandelbrot():
    bpy.ops.mesh.primitive_plane_add(size=20000.0)
    obj = bpy.context.active_object
    mandelbrot.Mapping.write_new(obj, complex(-0.743643887037151, 0.13182590420533), 1.0e-6)
    obj["auto_resolution"] = False
    bpy.context.scene[mandelbrot.SCENE_KEY] = obj.name
    bpy.context.view_layer.update()
    return obj, Vector((0.0, 0.0, 1.0))


MAPS = {f"the sphere ({layout})": lambda state=state: make_sphere(state) for layout, state in SPHERES.items()}
MAPS["the Mandelbrot floor"] = make_mandelbrot


def height_of(obj):
    """How far the drone's camera is over the floor (world units), under 0 under it"""
    camera = np.array(bpy.context.scene.drone_rig.camera.matrix_world.translation, dtype=np.float64)
    if mandelbrot.CENTER in obj:
        return camera[2] - obj.matrix_world.translation.z
    return sphere.world_of(obj).height(sphere.map_point(obj, camera))


def put(side, up, down=DOWN):
    """The drone put where its camera's view is view_at()'s"""
    rig, wanted = bpy.context.scene.drone_rig, view_at(up, side, down)
    bpy.context.view_layer.update()
    held = rig.drone.matrix_world.inverted() @ rig.camera.matrix_world
    rig.drone.matrix_world = wanted @ held.inverted()
    bpy.context.view_layer.update()
    off = max(abs(a - b) for row, want in zip(rig.camera.matrix_world.normalized(), wanted) for a, b in zip(row, want))
    assert off < 1e-5, f"the camera is {off} off where it was put"
    return wanted


# ----- drawn -----

def view_at(up, side, down=DOWN):
    """A camera's matrix, HEIGHT from the floor over it (side 1) or under it (-1), looking down degrees from level
    toward it; one is the other's mirror image, its picture's right the other's left"""
    along = up.orthogonal().normalized()
    level, across = along, up.cross(along)
    ahead = math.cos(math.radians(down)) * level - side * math.sin(math.radians(down)) * up
    above = math.sin(math.radians(down)) * level + side * math.cos(math.radians(down)) * up
    turn = Matrix((-side * across, above, -ahead)).transposed()
    assert abs(turn.determinant() - 1.0) < 1e-6
    return Matrix.Translation(side * HEIGHT * up) @ turn.to_4x4()


def picture(obj, camera, resolution, clip_end=1000.0):
    """The floor alone as a view through a camera's matrix has it (height, width, 4), 0 where it isn't"""
    scene, (width, height) = bpy.context.scene, SIZE
    data = scene.drone_rig.camera.data
    data.clip_start, data.clip_end, data.angle = 0.01, clip_end, math.radians(80)
    window = scene.drone_rig.camera.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=width, y=height)
    view = camera.inverted()
    offscreen = gpu.types.GPUOffScreen(width, height, format='RGBA32F')
    if mandelbrot.CENTER in obj:
        obj["resolution"] = resolution
        context = SimpleNamespace(region=SimpleNamespace(width=width, height=height), region_data=SimpleNamespace(
            view_matrix=view, window_matrix=window, view_perspective='PERSP'))
        drawing = mandelbrot.floor_for(obj)
        drawing.draw(context, scene, obj, mandelbrot.mapping_of(obj))
    with offscreen.bind():
        framebuffer = gpu.state.active_framebuffer_get()
        framebuffer.clear(color=(0.0, 0.0, 0.0, 0.0), depth=1.0)
        if mandelbrot.CENTER in obj:
            drawing.draw(context, scene, obj, mandelbrot.mapping_of(obj))
        else:
            sphere.floor().draw_view(scene, obj, view, window, width, height, clip_end, 1.0, resolution)
        pixels = framebuffer.read_color(0, 0, width, height, 4, 0, 'FLOAT')
    pixels.dimensions = width * height * 4
    pixels = np.array(pixels, np.float32).reshape(height, width, 4)
    offscreen.free()
    return pixels


def keep(name, pixels):
    if FOLDER is not None:
        os.makedirs(FOLDER, exist_ok=True)
        np.save(os.path.join(FOLDER, name + ".npy"), pixels)


def drawn(name, obj, up):
    for resolution in (1.0, 0.5):
        seen = {}
        for side in (1, -1):
            seen[side] = picture(obj, put(side, up), resolution)
            keep(f"{name} {'over' if side > 0 else 'under'} {resolution}", seen[side])
        there = {side: float(np.mean(pixels[..., 3] > 0.0)) for side, pixels in seen.items()}
        other = float(np.mean(np.abs(seen[1] - seen[-1][:, ::-1]).max(axis=2) > OFF))
        check(f"{name} drawn from under it, at {resolution} of the view's resolution",
              there[1] > 0.6 and float(seen[1][..., :3].std()) > 0.02 and other <= FEW,
              f"on {100 * there[-1]:.1f}% of the view, on {100 * there[1]:.1f}% from over it, {100 * other:.2f}% of the "
              f"pixels not as in a mirror")


# ----- selected -----

def select(obj):
    for other in bpy.context.selected_objects:
        other.select_set(False)
    if obj is not None:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = obj


def clicked(name, obj, up):
    """What a click selects that hit nothing else, as the Fly operator's does"""
    scene = bpy.context.scene
    for side in (1, -1):
        for toward, down in (("toward", DOWN), ("away from", -DOWN)):
            select(None)
            put(side, up, down)
            mandelbrot.select_floor_if_looking_at_it(scene, scene.drone_rig.camera)
            sphere.select_if_looking_at_it(scene, scene.drone_rig.camera)
            # (from inside a sphere every way out meets it)
            wanted = toward == "toward" or (side < 0 and sphere.is_sphere(obj))
            check(f"{name} by a click {toward} it from {'over' if side > 0 else 'under'} it",
                  obj.select_get() == wanted, "selected" if obj.select_get() else "not selected")


def crossed(name, obj, up):
    """Stop at surface's crossing, both ways through"""
    crossing = sphere.crossing if sphere.is_sphere(obj) else hand_flown.flight.mesh_crossing
    for side in (1, -1):
        a, b = (np.array(up * h * side, dtype=np.float64) for h in (1.0, -0.5))
        found = crossing(obj, a, b)
        check(f"{name} crossed from {'over' if side > 0 else 'under'} it",
              found is not None and np.allclose(found, (side, -0.5 * side), atol=1e-5),
              "no crossing" if found is None else f"a step from {found[0]:.3g} to {found[1]:.3g} over it")


# ----- flown -----

def zoom_of(obj):
    """How often the map has looped, dives less climbs"""
    if sphere.is_sphere(obj):
        return int(obj[sphere.STATE].removeprefix("ico ").split()[0]) / 3
    return -mandelbrot.mapping_of(obj).place.log2_units() / 3


class Flight:
    """The real Fly operator over a map of its own, its drone at rest on a side of the floor and looking down degrees
    toward it, thrusting the way it looks"""

    def __init__(self, make, side, down, selected):
        scene, self.throttle = fresh_scene(), 0.0
        self.obj, up = make()
        settings, control = json.loads(designs.scaling_config(2)), scene.control_settings
        for key, value in {**settings, **settings["auto_scale_config"]}.items():
            if key in control.bl_rna.properties:
                setattr(control, key, value)
        control.flight_mode, control.horizon, control.auto_deselect = '3D', False, False
        scene.drone_physics.gravity, scene.drone_physics.camera_tilt = 0.0, math.pi / 2
        scene.control_axes.throttle = str(THROTTLE)
        hand_flown.controls.read_axes = lambda _controller: [self.throttle * (axis == THROTTLE) for axis in range(16)]
        physics.state = None
        select(self.obj if selected else None)
        put(side, up, down)
        hand_flown.fly(5)

    def on(self, frames, throttle):
        """The drone's heights over the floor, frame by frame"""
        self.throttle, heights = throttle, []
        for _ in range(frames):
            hand_flown.play(1)
            heights.append(height_of(self.obj))
        return heights


def flown(name, make):
    loops = {}
    for side in (1, -1):
        flight = Flight(make, side, 80.0, True)
        before = zoom_of(flight.obj)
        heights = flight.on(FRAMES, 0.5)
        loops[side] = zoom_of(flight.obj) - before
        hand_flown.land()
        check(f"{name} dived at from {'over' if side > 0 else 'under'} it",
              min(h * side for h in heights) > 0.0 and loops[side] >= 5.0,
              f"{loops[side]:.1f} loops, the drone {min(heights):.3g} to {max(heights):.3g} over it")
    check(f"{name} dived at the same from both sides", abs(loops[1] - loops[-1]) < 1.5,
          f"{loops[1]:.1f} loops from over it, {loops[-1]:.1f} from under it")

    flight = Flight(make, 1, 80.0, False)
    heights = flight.on(FRAMES, 0.5)
    through = next((k for k, h in enumerate(heights) if h < 0.0), None)
    select(flight.obj)
    after = flight.on(30, 0.0)
    hand_flown.land()
    # (a frame on it's where it was going, or it's held where it was: not thrown anywhere)
    step, first = heights[-2] - heights[-1], heights[-1] - after[0]
    check(f"{name} flown through, let go, and selected under it", through is not None and max(after) < 0.0 <= first
          and first <= 1.5 * step, f"through in frame {through}, selected {heights[-1]:.3g} over it, then {after[0]:.3g} "
          f"and at last {after[-1]:.3g}")


# (each line as it's told: what came before a crash is seen)
sys.stdout.reconfigure(line_buffering=True)
# (without a window)
gpu.init()
print("UNDER FLOOR drawn by", gpu.platform.backend_type_get(), gpu.platform.renderer_get(), gpu.platform.version_get())
for name, make in MAPS.items():
    fresh_scene()
    obj, up = make()
    drawn(name, obj, up)
    clicked(name, obj, up)
    crossed(name, obj, up)
    flown(name, make)
print(f"UNDER FLOOR {'FAIL: ' + '; '.join(failed) if failed else 'PASS'}")
if failed:
    sys.exit(1)
