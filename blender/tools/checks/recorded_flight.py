"""A recorded flight past the timeline's end, and flights and maps through undo and redo. 6 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/recorded_flight.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). The real
Fly operator with a made-up controller, its timer's events and playback's frames made here, playback starting over at
the timeline's end as Blender's does:
- a flight five times as long as the timeline, recorded by Record, with a preview range too, from the timeline's last
  frame on, and by Record Camera: the timeline grows with it (until 25 December 2026 the flight went on recording over
  its own start);
- an undo after landing takes back the flight and nothing before it, and redo brings it back (until 25 December 2026
  the recording was gone for good, and what was done before the flight was taken back with it);
- an undo in flight, after a setting changed in flight, lands the drone and keeps the flight and the setting, and the
  next ones take them back; a redo in flight lands too (Blender crashed);
- Tile Selected Object after a flight that's undone, and after a flight and another file: a whole map, its levels scaled
  about the camera the file has (until 25 December 2026 it failed: it took the flight's camera, which was gone, hid the
  object and left half a map);
- a flight over a map after one over it undone, or redone: it starts, and draws what it does in a file just opened
  (until 25 December 2026 it failed: it went on to draw in objects the undo had taken away).
Each time but with the maps, the recording's replay (the camera Record Camera keyed) is held to where the flight had
the camera on every frame.
Prints a RECORDED FLIGHT line a case, then RECORDED FLIGHT PASS; an assertion fails otherwise."""
import math
import os
import sys
import tempfile
from types import SimpleNamespace

import bpy
from mathutils import Matrix


def module(name):
    return next(found for key, found in sys.modules.items() if key.endswith("eternal_return." + name))


controls, flight, gamepad, physics = (module(name) for name in ("controls", "flight", "gamepad", "physics"))
TIMER = SimpleNamespace(type='TIMER')
operator = None              # the Fly operator last started
shown = {}                   # where the flight had the camera, by the frame


def sticks(_controller):
    """Some thrust, and a roll from side to side, so no two stretches of a flight are alike"""
    scene = bpy.context.scene
    axes = [0.0] * 16
    axes[int(scene.control_axes.throttle)] = 0.3
    axes[int(scene.control_axes.roll)] = 0.3 * math.sin(scene.frame_current / 7)
    return axes


controls.get_controller = lambda report: object()
controls.close_controller = lambda controller: None
controls.quit_sdl = lambda: None
controls.read_axes = sticks
gamepad.open_gamepad = lambda controller: None
start_flight = flight.FlightFeatures.start_flight


def started(self, context, controller):
    global operator
    operator = self
    start_flight(self, context, controller)


flight.FlightFeatures.start_flight = started


def flying():
    return bpy.context.window_manager.er_fly_modal_running


def camera_at(obj):
    return obj.matrix_world.translation.copy()


def play(frames):
    """The flight flown on for so many frames of playback"""
    scene = bpy.context.scene
    for _ in range(frames):
        for _ in range(4):
            assert operator.modal(bpy.context, TIMER) == {'PASS_THROUGH'}, "the flight stopped"
        first, last = ((scene.frame_preview_start, scene.frame_preview_end) if scene.use_preview_range
                       else (scene.frame_start, scene.frame_end))
        scene.frame_set(scene.frame_current + 1 if scene.frame_current < last else first)
        shown[scene.frame_current] = camera_at(scene.drone_rig.camera)


def fly(frames):
    shown.clear()
    assert bpy.ops.er.fly() == {'RUNNING_MODAL'}
    play(frames)


def land():
    """The Fly button pressed again"""
    assert bpy.ops.er.fly() == {'CANCELLED'}
    assert operator.modal(bpy.context, TIMER) == {'CANCELLED'} and not flying()


def step(name):
    """The file as it is made an undo step, as an operator of Blender's does"""
    bpy.ops.ed.undo_push(message=name)


def recorded(case, frames, camera=None):
    """The Drone's recording, or the camera's Record Camera keyed, is the flight just flown, frame for frame"""
    scene = bpy.context.scene
    if camera is None:
        take = physics.Recording.of(scene.drone_rig.drone)
        assert take is not None, f"{case}: no recording on the Drone"
        assert take.end_frame() - take.start_frame == frames, f"{case}: {take.start_frame} to {take.end_frame()}"
        camera = scene.drone_rig.camera
    assert len(shown) == frames, f"{case}: {frames} frames flown over {len(shown)} of the timeline's"
    worst = 0.0
    for frame, place in shown.items():
        scene.frame_set(frame)
        worst = max(worst, (camera_at(camera) - place).length)
    print(f"RECORDED FLIGHT {case}: {frames} frames, {worst:.1e} off, the timeline to {scene.frame_end}")
    assert worst < 1e-5, f"{case}: {worst} off"
    assert scene.frame_end >= max(shown), f"{case}: the timeline ends before the flight"


bpy.ops.er.add_to_scene()
scene = bpy.context.scene
options = scene.flight_options

options.record = True
scene.frame_end = 20
fly(100)
land()
recorded("past the end", 100)

scene.use_preview_range, scene.frame_preview_start, scene.frame_preview_end = True, 5, 25
scene.frame_end = 200
scene.frame_set(5)
fly(100)
land()
recorded("past a preview range", 100)
assert scene.frame_preview_end >= 105 and scene.frame_end == 200

scene.use_preview_range, scene.frame_end = False, 20
scene.frame_set(20)
fly(40)
land()
recorded("from the timeline's last frame", 40)

options.record, options.record_camera, options.record_obj = False, True, "Camera"
scene.frame_end = 20
scene.frame_set(1)
fly(100)
# (it's keyed at the ticks: one more, for the last frame)
operator.modal(bpy.context, TIMER)
land()
recorded("by Record Camera", 100, bpy.data.objects["Camera"])

options.record, options.record_camera = True, False
scene.frame_end = 20
scene.frame_set(1)
earlier = set(bpy.data.actions.keys())


def new_recording():
    return bool(set(bpy.data.actions.keys()) - earlier)


step("start")
bpy.data.objects["Cube"].location.x = 7.0
step("the cube moved")
fly(30)
land()
bpy.ops.ed.undo()
assert not new_recording() and bpy.context.scene.frame_end == 20, "an undo after landing leaves something of the flight"
assert bpy.data.objects["Cube"].location.x == 7.0, "an undo after landing took back what was before the flight"
bpy.ops.ed.redo()
recorded("undone and redone after landing", 30)

bpy.ops.ed.undo()
fly(15)
bpy.context.scene.control_settings.max_thrust = 20.0
step("a setting in flight")
play(15)
bpy.ops.ed.undo()
assert not flying() and operator.modal(bpy.context, TIMER) == {'CANCELLED', 'PASS_THROUGH'}, "an undo leaves it flying"
assert physics.recording is None and not physics.is_flying()
recorded("an undo in flight", 30)
assert bpy.context.scene.control_settings.max_thrust == 20.0
bpy.ops.ed.undo()
assert bpy.context.scene.control_settings.max_thrust == 20.0 and new_recording()
bpy.ops.ed.undo()
assert bpy.context.scene.control_settings.max_thrust != 20.0 and not new_recording()
assert bpy.data.objects["Cube"].location.x == 7.0
bpy.ops.ed.redo()
bpy.ops.ed.redo()
recorded("an undo in flight, undone and redone", 30)

bpy.ops.ed.undo()
bpy.ops.ed.undo()
fly(30)
bpy.ops.ed.redo()
assert not flying() and operator.modal(bpy.context, TIMER) == {'CANCELLED', 'PASS_THROUGH'}, "a redo leaves it flying"
recorded("a redo in flight", 30)


def tiled(case):
    """Tile Selected Object, pressed on a new sphere"""
    bpy.ops.mesh.primitive_uv_sphere_add(radius=3.0, location=(20.0, 0.0, 0.0))
    ball = bpy.context.object
    bpy.context.view_layer.update()
    assert bpy.ops.er.tile_object(tiles=200) == {'FINISHED'}
    camera = bpy.context.scene.drone_rig.camera
    pushed = [obj for obj in bpy.context.object.children if "sub_push" in obj]
    drivers = [curve.driver for obj in pushed for curve in obj.animation_data.drivers]
    aimed = [variable.targets[0].id for driver in drivers for variable in driver.variables if variable.name in "xyz"]
    print(f"RECORDED FLIGHT a map after {case}: {len(pushed)} levels, {len(drivers)} drivers")
    assert ball.hide_get() and len(pushed) > 1 and len(drivers) == 6 * len(pushed), f"after {case}: half a map"
    assert len(aimed) == 3 * len(pushed) and set(aimed) == {camera}, f"after {case}: its levels follow another camera"
    assert all(driver.is_valid for driver in drivers), f"after {case}: a level's driver is off"


def undo_and_redo():
    """The last flight undone, Fly pressed with no controller there (it gets the maps ready, and stops), and redone"""
    bpy.ops.ed.undo()
    found, controls.get_controller = controls.get_controller, lambda report: None
    assert bpy.ops.er.fly() == {'CANCELLED'}
    controls.get_controller = found
    bpy.ops.ed.redo()


def flown_again(case, back):
    """A flight started close to the map just made, as in a file just opened, taken back (back()), and another from the
    same place: it starts, and draws what the first did"""
    step("a map")
    module("surface").forget()
    pictures = []
    for again in (False, True):
        bpy.context.scene.drone_rig.drone.matrix_world = Matrix.Translation((16.9, 0.0, 0.0))
        bpy.context.view_layer.update()
        before = set(bpy.data.objects.keys())
        fly(0)
        land()
        found = next(obj for obj in bpy.context.scene.objects if "surface_state" in obj)
        pictures.append(sorted(len(obj.data.vertices) for obj in found.children if len(obj.data.vertices)))
        if not again:
            assert set(bpy.data.objects.keys()) - before, f"{case}: a flight made no level of its own to take back"
            back()
    print(f"RECORDED FLIGHT {case}: {len(pictures[1])} levels and floors drawn")
    assert pictures[0] == pictures[1], f"{case}: drawn otherwise: {pictures}"


bpy.context.scene.flight_options.record = False
step("before the last flights")
fly(5)
land()
bpy.ops.ed.undo()
tiled("a flight undone")
flown_again("another flight after one by a map undone", bpy.ops.ed.undo)
bpy.ops.ed.undo()
flown_again("another flight after one redone", undo_and_redo)

fly(5)
land()
with tempfile.TemporaryDirectory() as folder:
    saved = os.path.join(folder, "flown.blend")
    bpy.ops.wm.save_as_mainfile(filepath=saved)
    bpy.ops.wm.open_mainfile(filepath=saved)
tiled("a flight and another file")
print("RECORDED FLIGHT PASS")
