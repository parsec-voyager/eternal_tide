"""A solid fractal in a real window, beside a mesh of the same whole pieces (light), or flown
by the real Fly operator with a made-up controller (fly): window.py -- light|fly <out folder> <map.blend's folder>"""
import base64
import importlib
import json
import math
import os
import sys
import time
import traceback
import types
from fractions import Fraction

import bpy
import numpy as np
from mathutils import Euler, Vector

what, out, folder = sys.argv[sys.argv.index("--") + 1:][:3]
HERE = os.environ["TOOLS"]  # (the checkout's blender/tools)
sys.path.insert(0, HERE)


def script(path):
    """A tool's functions, its main() not run"""
    made = types.ModuleType("made")
    made.__file__ = path
    sys.argv = [sys.argv[0], "--"]
    exec(compile(open(path).read().rsplit("\nmain()", 1)[0], path, "exec"), made.__dict__)
    return made


C = script(os.path.join(HERE, "checks", "copies_drawn.py"))
copies, looks, scene, state = C.copies, C.copies_look, bpy.context.scene, {}


def ctx():
    window = bpy.context.window_manager.windows[0]
    area = max((x for x in window.screen.areas if x.type == 'VIEW_3D'), key=lambda x: x.width)
    return dict(window=window, screen=window.screen, area=area,
                region=next(x for x in area.regions if x.type == 'WINDOW'), space_data=area.spaces[0])


def after(seconds, do):
    def guarded():
        try:
            do()
        except Exception:
            traceback.print_exc()
            sys.stdout.flush()
            os._exit(1)
    bpy.app.timers.register(guarded, first_interval=seconds)


def picture(name, show=False):
    import OpenImageIO
    path = os.path.join(out, name + ".png")
    with bpy.context.temp_override(**ctx()):
        bpy.ops.screen.screenshot_area(filepath=path)
    image = OpenImageIO.ImageInput.open(path)
    spec = image.spec()
    pixels = np.array(image.read_image(0, 0, 0, 3, "float")).reshape(spec.height, spec.width, 3)
    if pixels.std() < 0.01:
        # (Blender's own picture of an OpenGL window is black, and would be the same for the map and the mesh)
        print(f"WINDOW {name}: a blank picture, nothing compared", flush=True)
        os._exit(1)
    if show:
        # (into the job's log, the one thing that can be read from outside: a small JPEG)
        step = max(1, spec.width // 800)
        small = pixels[::step, ::step]
        to = OpenImageIO.ImageOutput.create(path[:-4] + ".jpg")
        about = OpenImageIO.ImageSpec(small.shape[1], small.shape[0], 3, "uint8")
        about.attribute("Compression", "jpeg:72")
        to.open(path[:-4] + ".jpg", about)
        to.write_image(np.ascontiguousarray(small))
        to.close()
        text = base64.b64encode(open(path[:-4] + ".jpg", "rb").read()).decode()
        for i in range(0, len(text), 4000):
            print(f"PICTURE {name} {text[i:i + 4000]}")
        sys.stdout.flush()
    return pixels


def bare():
    space = ctx()["space_data"]
    space.show_gizmo = space.show_region_ui = space.show_region_toolbar = False
    space.show_region_header = space.show_region_tool_header = False
    for name in dir(space.overlay):
        if name.startswith("show_") and name != "show_overlays" and isinstance(getattr(space.overlay, name), bool):
            setattr(space.overlay, name, False)
    for obj in list(scene.objects):
        if obj.type != 'CAMERA' and (obj.name in ("Drone", "clip_end") or obj.parent and obj.parent.name == "Drone_Camera"):
            obj.hide_viewport = True


def light():
    bare()
    after(1.0, light_view)


def light_view():
    space, region = ctx()["space_data"], ctx()["region"]
    obj = copies.copies_objects(scene)[0]
    space.shading.type, space.shading.show_cavity, space.shading.show_shadows = 'SOLID', False, False
    world = copies.map_of(obj)
    file = json.loads(world.file(obj[copies.STATE]))
    for kind in file["rules"]["kinds"].values():
        kind["whole"]["pixels"] = 24.0
    copies.set_map(obj, json.dumps(file))
    world = copies.map_of(obj)
    looks.FRAGMENT_HEAD = looks.FRAGMENT_HEAD.replace("#if CHECK", "#if 1", 1)
    copies.drawing().shaders.clear()
    copies.drawing().kinds.clear()
    # (seen from beside a wall, wherever the file has the map)
    beside = world.moved(obj[copies.STATE], (0.31, 0.23, 0.17))
    far = world.measure(beside, (0.0, 0.0, 0.0), 1.0e-9)[0]
    doublings = math.ceil(math.log2(8.0 / copies.size_of(obj) / far))
    obj[copies.STATE] = world.scaled(beside, 2.0 ** doublings, (0.0, 0.0, 0.0))
    view = space.region_3d
    view.view_perspective, space.lens, space.clip_start, space.clip_end = 'PERSP', 30, 0.5, 900
    at = obj.matrix_world.translation
    turn = C.toward_wall(obj, world, obj[copies.STATE]) @ Euler((0.4, 0.3, 0)).to_quaternion()
    view.view_rotation, view.view_distance = turn, 10.0
    view.view_location = at + turn @ Vector((0, 0, -10.0))
    view.update()
    scene["fog_distance"] = 60.0
    scene.update_tag()
    state["obj"] = obj
    after(1.0, light_mesh)


def light_mesh():
    region, view, obj = ctx()["region"], ctx()["space_data"].region_3d, state["obj"]
    eye = types.SimpleNamespace(pixel=2.0 / (view.window_matrix[1][1] * region.height), clip_end=900.0)
    whole = C.mesh_of(obj, copies.map_of(obj), obj[copies.STATE], eye)
    whole.data.materials.append(bpy.data.materials["Fog_look"])
    print("WINDOW", bpy.app.version_string, region.width, region.height, "mesh faces", len(whole.data.polygons), flush=True)
    state.update(whole=whole, jobs=[(mode, kind) for mode in ("SOLID", "RENDERED") for kind in ("mesh", "map")], seen={})
    after(0.5, light_next)


def light_next():
    if "now" in state:
        mode, kind = state.pop("now")
        state["seen"][kind] = picture(f"{mode.lower()}_{kind}", show=kind == "map")
        if kind == "map":
            steps = np.abs(state["seen"]["map"] - state["seen"]["mesh"]).max(-1) * 255.0
            mesh = 255.0 * state["seen"]["mesh"]
            inner = np.ones(steps.shape, bool)
            for axis, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
                inner &= np.abs(mesh - np.roll(mesh, by, axis)).max(-1) < 3.0
            print(f"WINDOW {mode}: map beside mesh, {inner.sum()} pixels away from edges: off by "
                  f"{np.percentile(steps[inner], (50, 90, 99)).round(2).tolist()} of 255 (50, 90, 99 in 100)", flush=True)
    if not state["jobs"]:
        os._exit(0)
    mode, kind = state["now"] = state["jobs"].pop(0)
    ctx()["space_data"].shading.type = mode
    state["whole"].hide_viewport, state["obj"].hide_viewport = kind != "mesh", kind != "map"
    ctx()["area"].tag_redraw()
    after(4.0, light_next)


def fly():
    package = "bl_ext.user_default.eternal_return."
    controls, gamepad, sound = (importlib.import_module(package + name) for name in ("controls", "gamepad", "sound"))
    flights = script(os.path.join(HERE, "flight_sim.py"))
    path = next(os.path.join(folder, "flights", x) for x in os.listdir(os.path.join(folder, "flights")) if "_dive" in x)
    start = json.load(open(path))["start"]
    sticks = [{"t": 0.0, "throttle": 0.0, "click": 0}, {"t": 2.0, "click": 0}, {"t": 2.01, "click": 1},
              {"t": 4.0, "throttle": 0.0}, {"t": 5.0, "throttle": 0.5}]
    space, region = ctx()["space_data"], ctx()["region"]
    space.shading.type, space.region_3d.view_perspective = os.environ.get("MODE", "RENDERED"), 'CAMERA'
    scene.render.resolution_x, scene.render.resolution_y = region.width, region.height
    drone, camera = bpy.data.objects["Drone"], bpy.data.objects["Drone_Camera"]
    floats = lambda p: Vector([float(Fraction(x)) for x in p])
    in_drone = (camera.matrix_parent_inverse @ camera.matrix_basis).to_3x3().normalized()
    turn = (floats(start["look_at"]) - floats(start["location"])).to_track_quat('-Z', 'Y').to_matrix()
    drone.rotation_mode, drone.rotation_euler = 'XYZ', (turn @ in_drone.inverted()).to_euler('XYZ')
    bpy.context.view_layer.update()
    kind = next(v for v in vars(flights).values() if isinstance(v, type) and hasattr(v, "axes"))
    controller = kind(sticks, scene) if kind.__init__.__code__.co_argcount > 2 else kind(sticks)
    controls.get_controller, controls.close_controller = lambda report: object(), lambda c: None
    controls.quit_sdl, gamepad.open_gamepad = lambda: None, lambda c: None
    sound.PropellerSound = type("Quiet", (), {"update": lambda self, *a: None, "stop": lambda self: None})
    begun = time.perf_counter()
    controls.read_axes = lambda c: controller.axes(time.perf_counter() - begun)
    frames, draw_view = [], copies.Drawing.draw_view

    def timed(self, *a, **k):
        t = time.perf_counter()
        draw_view(self, *a, **k)
        now = time.perf_counter()
        obj = copies.copies_objects(scene)[0]
        frames.append((now - begun, 1000.0 * (now - t), obj[copies.STATE], self.waits, camera.matrix_world.to_scale().x))
    copies.Drawing.draw_view = timed
    with bpy.context.temp_override(**ctx()):
        print("FLY", bpy.ops.er.fly('INVOKE_DEFAULT'), flush=True)

    def end():
        picture("flown", show=True)
        times = np.array([f[0] for f in frames if f[0] > 5.0])
        calls, gaps = np.array([f[1] for f in frames if f[0] > 5.0]), 1000.0 * np.diff(times)
        moves = sum(a[2] != b[2] for a, b in zip(frames, frames[1:]))
        print(f"WINDOW flown: {len(frames)} frames, selected {[o.name for o in bpy.context.selected_objects]}, {moves} "
              f"loops and recenters, {frames[-1][3]} waits, log2 of a map unit {scene.get('er_unit_log2', 0)}; from 5 s "
              f"on {1000.0 / gaps.mean():.0f} frames a second, a frame {np.percentile(gaps, (50, 99, 100)).round(1)} ms, "
              f"a draw call {np.percentile(calls, (50, 99, 100)).round(2)} ms (50, 99, 100 in 100)", flush=True)
        os._exit(0)
    after(25.0, end)


def begin():
    with bpy.context.temp_override(**ctx()):
        bpy.ops.screen.screen_full_area(use_hide_panels=True)
    after(1.0, light if what == "light" else fly)


after(3.0, begin)
