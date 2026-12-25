"""A recorded flight through undo and redo. 3 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/recorded_flight.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). The real
Fly operator with a made-up controller, its timer's events and playback's frames made here:
- an undo after landing takes back the flight and nothing before it, and redo brings it back (until 25 December 2026
  the recording was gone for good, and what was done before the flight was taken back with it);
- an undo in flight, after a setting changed in flight, lands the drone and keeps the flight and the setting, and the
  next ones take them back; a redo in flight lands too (Blender crashed).
Each time, the recording's replay is held to where the flight had the camera on every frame.
Prints a RECORDED FLIGHT line a case, then RECORDED FLIGHT PASS; an assertion fails otherwise."""
import math
import sys
from types import SimpleNamespace

import bpy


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
        scene.frame_set(scene.frame_current + 1)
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


def recorded(case, frames):
    """The Drone's recording is the flight just flown, frame for frame"""
    scene = bpy.context.scene
    take = physics.Recording.of(scene.drone_rig.drone)
    assert take is not None, f"{case}: no recording on the Drone"
    assert take.end_frame() - take.start_frame == frames, f"{case}: {take.start_frame} to {take.end_frame()}"
    worst = 0.0
    for frame, place in shown.items():
        scene.frame_set(frame)
        worst = max(worst, (camera_at(scene.drone_rig.camera) - place).length)
    print(f"RECORDED FLIGHT {case}: {frames} frames, {worst:.1e} off")
    assert worst < 1e-5, f"{case}: {worst} off"


bpy.ops.er.add_to_scene()
scene = bpy.context.scene
scene.flight_options.record = True
step("start")
bpy.data.objects["Cube"].location.x = 7.0
step("the cube moved")
fly(30)
land()
bpy.ops.ed.undo()
assert not bpy.data.actions, "an undo after landing leaves something of the flight"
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
assert bpy.context.scene.control_settings.max_thrust == 20.0 and bpy.data.actions
bpy.ops.ed.undo()
assert bpy.context.scene.control_settings.max_thrust != 20.0 and not bpy.data.actions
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

print("RECORDED FLIGHT PASS")
