"""The flight in the air, if there is one (current): the one owner of all that Fly sets up, and the one way out of it.

Flight.take_off() sets up, in this order, the controller, the drone's physics and its recording, the maps where it
starts, the core's drone, what flies it at the frames, Sync Mode, the sound, playback and the tick's timer. Each is put
on one stack with what takes it down again, as it's set up. Flight.land() takes down what's there, the last first, and
puts the flight in an undo step. Every way out goes through it: Esc, the Fly button, an error in a tick or in a frame,
a start that fails halfway, an undo or a redo, another file, and Blender or the add-on closing.

Until 25 December 2026 a start set these up in three functions, and three ways of ending it each took down their own
part. A start that failed left the rest behind: with no audio device and a Drone Sound picked, each press of Fly left
the handlers, the physics (no recording replays while there are any), Sync Mode and the collector's hold as in a
flight.
"""
import contextlib
import traceback

import bpy

from . import background
from . import camera_take
from . import controls
from . import core_flight
from . import flight
from . import gamepad
from . import horizon
from . import hud
from . import physics
from . import sound
from . import takes
from . import velocity

# The modal timer's interval, in seconds: one tick of flight each
TICK_INTERVAL = 0.01

# The Flight in the air, from the start of its take off to its landing, else None
current = None
# The first and the last frame of the last flight, for Bake Animation
last_frames = 1, 250


class Flight:
    """A flight by operator, the Fly operator that ticks it (flight.FlightFeatures), in the scene it's started in,
    whichever one the window shows when it lands"""

    def __init__(self, operator, context):
        self.operator, self.scene, self.scene_uid = operator, context.scene, context.scene.session_uid
        self.controller = None
        self.gamepad = None
        self.sound = None
        # Whether it's in the air (all set up), its inputs are recorded, and the frames it starts at and the timeline
        # ended at before it
        self.flying = self.recorded = False
        self.start_frame, self.timeline_end = self.scene.frame_current, timeline_end(self.scene)
        self._ends = contextlib.ExitStack()

    def take_off(self, context):
        """Set everything up, and fly: True. If it can't, False after saying why, with everything as it was."""
        global current
        current = self
        try:
            self.flying = self._set_up(context)
        except Exception:
            traceback.print_exc()
            self.land("The drone couldn't start, after an error. See the system console for details.")
            return False
        if not self.flying:
            self.land()
        return self.flying

    def land(self, error=None, undo_step=True):
        """Take down what was set up, the last first, each whatever becomes of the others, and say so, or what error
        ended it. Does nothing once it has landed.

        A flight is an undo step of its own: Ctrl+Z takes back the flight, recording and all, and nothing before it, and
        redo brings it back. (Until 25 December 2026 it was in no step: Ctrl+Z after landing deleted its recording for
        good, and took back what was done before the flight with it.) Without undo_step when the file goes."""
        global current
        if current is not self:
            return
        current = None
        try:
            self._ends.close()
        except Exception:
            traceback.print_exc()
        if self.flying:
            self.operator.report({'INFO'}, self._landed())
        if error is not None:
            self.operator.report({'ERROR'}, error)
        if self.flying and undo_step:
            bpy.ops.ed.undo_push(message="Fly")
        self.flying = False

    def _set_up(self, context):
        """Everything a flight needs set up, False after saying why if it can't fly. What only looks comes first, so
        that Fly pressed with no drone or no controller changes nothing in the file."""
        operator, scene, ends = self.operator, self.scene, self._ends
        if not operator.find_drone(context) or not flight.can_fly(operator.report):
            return False

        ends.callback(controls.quit_sdl)
        self.controller = controls.get_controller(operator.report)
        if self.controller is None:
            return False
        ends.callback(controls.close_controller, self.controller)
        # The HUD's gimbals read a gamepad's sticks as SDL maps them
        self.gamepad = gamepad.open_gamepad(self.controller)
        ends.callback(gamepad.close_gamepad, self.gamepad)
        hud.gimbal_axes = gamepad.gimbal_axes(self.gamepad)

        ends.callback(self._stop_drone)
        ends.callback(camera_take.land)
        if not operator.prepare_flight(context):
            return False
        self.recorded = physics.recording is not None

        # The drone flies on at every frame change (flight.fly_frame()), and the garbage collector leaves what's
        # long-lived alone
        ends.callback(background.hold_heap, False)
        background.hold_heap(True)
        ends.callback(flight.set_flight_handlers, False)
        flight.set_flight_handlers(True)

        # Every frame played, and simulated: none skipped to keep up with real time
        ends.callback(setattr, scene, "sync_mode", scene.sync_mode)
        scene.sync_mode = 'NONE'

        self.sound = sound.PropellerSound(operator.report)
        ends.callback(self.sound.stop)

        ends.callback(stop_playback)
        start_playback()

        window_manager = context.window_manager
        timer = window_manager.event_timer_add(TICK_INTERVAL, window=context.window)
        ends.callback(window_manager.event_timer_remove, timer)
        # (what the panel, the HUD and the bridge ask, and nothing sets but this)
        ends.callback(setattr, window_manager, "er_fly_modal_running", False)
        window_manager.er_fly_modal_running = True
        # Last: from here on Blender hands the operator its events, whatever its execute() returns
        window_manager.modal_handler_add(operator)
        return True

    def _stop_drone(self):
        """The core's drone and the physics let go. The drone stays where the flight left it, for the next one to go on
        from (physics.py), and a recorded flight goes back to its first frame, ready to replay (physics.Recorder)."""
        global last_frames
        # Nothing measures the horizon once flying stops, and the drone may be moved anywhere. The velocity marker would
        # go on showing the flight's last velocity.
        horizon.set_level()
        horizon.set_pivot()
        velocity.set_shown(False)
        for control in flight.STICKS:
            flight.dict_controls[control] = 0.0

        core_flight.stop()
        # (before physics.stop(), which puts the timeline back; and the scene may have been deleted in flight)
        scene = takes.by_uid(bpy.data.scenes, self.scene_uid)
        if self.flying and scene is not None:
            last_frames = self.start_frame, scene.frame_current
        physics.stop()

    def _landed(self):
        said = "Landed."
        if self.recorded:
            said += " The flight's inputs are keyed on the Drone: play the timeline to replay it."
        # (flight.make_room())
        scene = takes.by_uid(bpy.data.scenes, self.scene_uid)
        end = timeline_end(scene) if scene is not None else self.timeline_end
        if end != self.timeline_end:
            said += f" It was longer than the timeline, which now ends at frame {end}."
        return said


def timeline_end(scene):
    """The last frame playback plays"""
    return scene.frame_preview_end if scene.use_preview_range else scene.frame_end


def start_playback():
    """The timeline played, if it isn't yet (animation_play() toggles it)"""
    screen = bpy.context.screen
    if screen is not None and not screen.is_animation_playing:
        bpy.ops.screen.animation_play()


def stop_playback():
    """The timeline stopped where it is, not put back where it started: the drone goes on from there"""
    screen = bpy.context.screen
    if screen is not None and screen.is_animation_playing:
        bpy.ops.screen.animation_cancel(restore_frame=False)


@bpy.app.handlers.persistent
def land_before_undo(_scene, _depsgraph=None):
    """An undo while flying (Ctrl+Z, the Edit menu) lands the drone first. It puts other data in the place of the
    file's, and the flight holds on to what was there: until 25 December 2026 a recorded one went on to write into its
    freed keyframes, which crashed Blender. Landed, the flight is an undo step (Flight.land()), and one more is made
    after it for the undo to take back: so Ctrl+Z in flight lands and loses nothing, and the next one takes back the
    flight."""
    if current is not None:
        current.land()
        bpy.ops.ed.undo_push(message="Land")


@bpy.app.handlers.persistent
def land_before_redo(_scene, _depsgraph=None):
    """A redo while flying lands the drone likewise. The flight's step is the newest then, with nothing after it to
    redo."""
    if current is not None:
        current.land()


HANDLERS = (("undo_pre", land_before_undo), ("redo_pre", land_before_redo))


def register():
    for handlers, handler in HANDLERS:
        if handler not in getattr(bpy.app.handlers, handlers):
            getattr(bpy.app.handlers, handlers).append(handler)


def unregister():
    if current is not None:
        current.land()
    for handlers, handler in HANDLERS:
        if handler in getattr(bpy.app.handlers, handlers):
            getattr(bpy.app.handlers, handlers).remove(handler)
