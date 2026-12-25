"""Flying the drone: everything the Fly operator (operators.ER_OT_Fly) does each tick, and to get the drone and the maps
ready for a flight, as the FlightFeatures mixin the operator is made from, and what it flies with, as module globals
(the Drone, its camera, the selected object, the controls as the last tick read them). The core flies the drone, a frame
at a time (fly_frame(), core_flight.py); what's here is the add-on's own part of a flight: the selection, the maps'
loops and recenters, Keep Drone at Origin, Record Camera and the HUD. The flight itself, from Fly to landing, is
airborne.Flight's. The operator only reads the controller and plays the sound; the flight harness (tools/flight_sim.py)
runs these methods without it."""
import functools

import bpy
from . import scaling_settings
from . import core_flight
from . import endless
from . import fractal
from . import horizon
from . import hud
from . import mandelbrot
from . import map_objects
from . import odometer
from . import parts
from . import physics
from . import solid_sky
from . import sphere
from . import surface
from . import velocity
from . import world_origin
from . import controls
from . import gamepad
import mathutils
from mathutils import Matrix
from mathutils.bvhtree import BVHTree
import time
import math
import json
import numpy as np

# The longest frame, in seconds, the core flies: a long gap between two (the computer sleeping, macOS throttling Blender
# in the background) isn't flown as one huge step
MAX_FRAME_INTERVAL = 0.1

# How far the Drone_Camera can get from the world origin, in multiples of its clip_start, before Keep Drone at Origin
# moves the scene back under it. Like physics.RECENTER_DISTANCE, but for float32 rounding in world space. In multiples
# of clip_start, not of the drone's scale, since nothing closer than clip_start is drawn, and the HUD sits right
# there. At 500 times the scale, with a default clip start of 0.01 (50,000 times clip_start), float32 put the HUD
# up to 0.8 px off on a 1920 px wide frame, and it shook. At 5,000 times clip_start it's at most 0.1 px.
ORIGIN_DISTANCE = 5000.0

# Scaling config keys, as paths into the config JSON, for the control_settings property each one sets
SCALING_CONFIG_PATHS = {
    "loop": ("loop",),
    "loop_factor": ("loop_factor",),
    "wrap": ("wrap",),
    "wrap_split_axes": ("wrap_config", "wrap_split_axes"),
    "wrap_range": ("wrap_config", "wrap_range"),
    "wrap_split_axes_x": ("wrap_config", "wrap_split_axes_x"),
    "wrap_range_x": ("wrap_config", "wrap_range_x"),
    "wrap_split_axes_y": ("wrap_config", "wrap_split_axes_y"),
    "wrap_range_y": ("wrap_config", "wrap_range_y"),
    "wrap_split_axes_z": ("wrap_config", "wrap_split_axes_z"),
    "wrap_range_z": ("wrap_config", "wrap_range_z"),
    "wrap_rotation": ("wrap_config", "wrap_rotation"),
    "wrap_pivot": ("wrap_config", "wrap_pivot"),
    "auto_scale": ("auto_scale",),
    "auto_scale_mesh": ("auto_scale_config", "auto_scale_mesh"),
    "auto_scale_max_distance": ("auto_scale_config", "auto_scale_max_distance"),
    "auto_scale_max_at_start": ("auto_scale_config", "auto_scale_max_at_start"),
    "auto_scale_split_axes": ("auto_scale_config", "auto_scale_split_axes"),
    "auto_scale_x": ("auto_scale_config", "auto_scale_x"),
    "auto_scale_y": ("auto_scale_config", "auto_scale_y"),
    "auto_scale_z": ("auto_scale_config", "auto_scale_z"),
    "auto_scale_rotation": ("auto_scale_config", "auto_scale_rotation"),
    "tidal_lock": ("tidal_lock",),
    "tidal_lock_mesh": ("tidal_lock_config", "tidal_lock_mesh"),
    "tidal_lock_split_axes": ("tidal_lock_config", "tidal_lock_split_axes"),
    "tidal_lock_x": ("tidal_lock_config", "tidal_lock_x"),
    "tidal_lock_y": ("tidal_lock_config", "tidal_lock_y"),
    "tidal_lock_z": ("tidal_lock_config", "tidal_lock_z"),
    "tidal_lock_rotation": ("tidal_lock_config", "tidal_lock_rotation"),
    "horizon": ("horizon",),
    "horizon_mesh": ("horizon_config", "horizon_mesh"),
    "gravity_mesh": ("gravity_config", "gravity_mesh"),
    "min_scale": ("min_scale",),
    "max_scale": ("max_scale",),
}

# Scaling config keys written in degrees in the JSON, like the UI shows them, but stored in radians
SCALING_CONFIG_DEGREES = {"wrap_rotation", "auto_scale_rotation", "tidal_lock_rotation"}

# Scaling config keys that can be null for no value, mapped to the property that says whether they have one
SCALING_CONFIG_NULLABLE = {"wrap_pivot": "wrap_custom_pivot"}

dict_controls = {}

drone_obj = None
drone_camera = None
clip_end_obj = None
clip_end_ratio = None

selected_obj = None
selected_obj_bool = False

# world = bpy.context.scene.world

min_scale = scaling_settings.DEFAULT_MIN_SCALE

# The sticks the drone flies by
STICKS = ("throttle", "yaw", "pitch", "roll")

def rig_gravity():
    """The drone's own Gravity (the scene's physics, physics.DronePhysics), which pulls along the Drone object's Z
    axis, wherever tidal lock and orbit have turned it"""
    return bpy.context.scene.drone_physics.gravity

def held_selection():
    """The object the last tick found selected, or None: the drone's own, or one that's gone from the file since. Until
    the next tick nothing's selected then."""
    global selected_obj, selected_obj_bool
    try:
        if selected_obj_bool:
            selected_obj.session_uid
            return selected_obj
    except ReferenceError:
        selected_obj, selected_obj_bool = drone_camera, False
    return None


def anchored_map(obj):
    """sphere.py or surface.py if obj is one of their maps, else None: maps anchored at a point of a lattice drawn on a
    surface (a sphere's, or any mesh's faces), which loop about the anchor's point by powers of 2, keep the drone near
    it, and are measured to their surface, mesh mode or not"""
    if not isinstance(obj, bpy.types.Object):
        return None
    if sphere.is_sphere(obj):
        return sphere
    if surface.is_surface(obj):
        return surface
    return None


def loops_go_deeper(obj, scene):
    """Whether a loop about obj goes deeper into the same world, which only a self-similar one does: an endless map
    (fractals too), a sphere or surface map (substitution floors too), or the scene's Mandelbrot floor, which loops
    with the drone whatever is selected. Their loops relabel the world's meters (see odometer.py), so the HUD's Scale
    keeps going down as the drone dives. A loop about any other object (a plain mesh, vr_drone_simple's) only makes the
    drone the loop factor bigger next to the same mesh: there the drone's true scale is its Blender scale, and flying
    back out it reads its normal size again, not the loops' 64^-n."""
    if mandelbrot.floor_object(scene) is not None:
        return True
    if not isinstance(obj, bpy.types.Object):
        return False
    return anchored_map(obj) is not None or endless.is_endless(obj)


def scaling_config_text(text):
    """A scaling config Text's JSON, from its file when it's external and the file changed since Blender last read or
    wrote it (Text.is_modified): a .blend keeps its own copy of an external Text and doesn't reread the file on load,
    so without this an edited config file (like a map folder's surface_config) would stay unused until its Text was
    reloaded by hand in the Text Editor, map by map. Changes made to the Text inside Blender are kept as long as the
    file doesn't change after them (else the file wins, the conflict the Text Editor shows). Blender tells by the file's
    time, which a Text made in Blender and then given a filepath never recorded: its file wins until the Text is saved
    or reloaded in the Text Editor. The Text itself is left
    as it is: bpy.ops.text.reload crashes Blender without a Text Editor to run in. Whether it has a file is its
    filepath, not is_in_memory, which stays True for a Text made in Blender and then given a filepath (the map builds')."""
    if text.filepath and text.is_modified:
        try:
            with open(bpy.path.abspath(text.filepath, library=text.library), encoding="utf-8") as file:
                return file.read()
        except OSError:
            pass
    return text.as_string()


def get_camera_matrix():
    """drone_camera's world matrix as of now. Its own matrix_world is stale until the depsgraph updates after the drone
    moves, and an update in the tick (bpy.context.view_layer.update()) costs 1 to 2 ms: the Drone's and the HUD's
    geometry nodes read their own transforms, so every update evaluates them again, on top of the frame's own
    evaluation.

    While a flight's on, it's the core's pose (core_flight.py): the rig is written from it every frame, the triangle's
    vertices too, which the depsgraph's camera only follows once it evaluates them.

    Otherwise (at a flight's start, the Reset operators), it's worked out from the rig. The camera is parented to the
    vertices the drone's physics move, so with no flight on it moves with drone_obj as one piece: by the drone's move
    since the depsgraph last evaluated them, and by its own location, rotation and scale since.

    Worked out in float64 from the drone's location, rotation and scale (matrix_basis), which the depsgraph combines,
    rather than from the matrix_world last set, which they were rounded from. It then agrees with the depsgraph to a
    few float32 steps of the camera's position, as close as the depsgraph's own rounding (from matrix_world, it was up
    to 32 steps off). The matrices are compared exactly: mathutils takes matrices within 1e-7 of each other for equal,
    and at a small scale that's a real move."""
    if core_flight.current is not None:
        return core_flight.current.camera_matrix.copy()
    depsgraph = bpy.context.view_layer.depsgraph
    drone_eval, camera_eval = drone_obj.evaluated_get(depsgraph), drone_camera.evaluated_get(depsgraph)
    drone_matrix = np.array(drone_obj.matrix_basis if drone_obj.parent is None else drone_obj.matrix_world, dtype=np.float64)
    drone_matrix_eval = np.array(drone_eval.matrix_world, dtype=np.float64)
    camera_basis = np.array(drone_camera.matrix_basis, dtype=np.float64)
    camera_basis_eval = np.array(camera_eval.matrix_basis, dtype=np.float64)
    if np.array_equal(drone_matrix, drone_matrix_eval) and np.array_equal(camera_basis, camera_basis_eval):
        return camera_eval.matrix_world.copy()

    camera_world_eval = np.array(camera_eval.matrix_world, dtype=np.float64)
    drone_move = drone_matrix @ np.linalg.inv(drone_matrix_eval)
    camera_move = np.linalg.inv(camera_basis_eval) @ camera_basis
    return Matrix((drone_move @ camera_world_eval @ camera_move).tolist())


def evaluated_mesh(obj):
    """obj as Blender has worked it out, if it's a mesh object with something of it to measure to, else None: an object
    disabled in viewports (the monitor in the Outliner), itself or its collection, isn't worked out at all. (One hidden
    by H or the eye is.) Until 25 December 2026 no flight started with one selected, and one in the air stopped."""
    if obj.type != 'MESH':
        return None
    found = obj.evaluated_get(bpy.context.view_layer.depsgraph)
    return found if found.is_evaluated and found.data.vertices else None


def mesh_crossing(obj, start_location, end_location):
    """If the move from start_location to end_location (world units, float64) crosses obj's mesh, the signed distances
    of its start and end from the face it crosses, in world units. Otherwise, or without a mesh, None."""
    obj_eval = evaluated_mesh(obj)
    if obj_eval is None or not obj_eval.data.polygons:
        return None
    mesh = obj_eval.data

    # The ray cast finds the face, in the object's local space. Its float32 start and end can be millimeters off
    # far from the object's origin, so the ray reaches a little past the move at both ends.
    matrix = np.array(obj.matrix_world, dtype=np.float64)
    try:
        to_local = np.linalg.inv(matrix)
    except np.linalg.LinAlgError:
        # Scaled to 0 on an axis: no face has an outside to come from
        return None
    local_start = (to_local @ np.append(start_location, 1.0))[:3]
    local_flight = (to_local @ np.append(end_location, 1.0))[:3] - local_start
    local_length = np.linalg.norm(local_flight)
    if local_length == 0.0:
        return None
    direction = local_flight / local_length
    margin = 8 * float(np.spacing(np.float32(np.abs(local_start).max() + local_length)))
    hit, _location, _normal, index = obj_eval.ray_cast(mathutils.Vector(local_start - direction * margin),
                                                       mathutils.Vector(direction),
                                                       distance=local_length + 2 * margin)
    if not hit:
        return None

    # Which side of the face's plane the move starts and ends on, in world space and float64
    polygon = mesh.polygons[index]
    normal = np.linalg.inv(matrix[:3, :3]).T @ np.array(polygon.normal, dtype=np.float64)
    normal /= np.linalg.norm(normal)
    point = (matrix @ np.append(np.array(mesh.vertices[polygon.vertices[0]].co, dtype=np.float64), 1.0))[:3]
    start, end = normal @ (start_location - point), normal @ (end_location - point)
    return (start, end) if start > 0.0 >= end or start < 0.0 <= end else None


def move_world_origin(scene, location):
    """Move the scene by -location, so location ends up at the world origin (world_origin.move_to())"""
    shift = world_origin.move_to(scene, [offset + loc for offset, loc in zip(scene.drone_rig.world_offset, location)])

    # The core's drone moved with the world (a relabel), whoever moved it: Keep Drone at Origin, or Reset Locations
    # pressed mid-flight, which the core's next frame would otherwise undo, putting its drone back on the rig
    flown = core_flight.current
    if flown is not None and any(shift):
        flown.world_moved(drone_obj, shift)
        flown.write(drone_obj, drone_camera)


def make_room(scene):
    """While the flight is recorded (Record, or Record Camera onto a camera), the timeline goes on past the frame it's
    at: its End, and the preview range's if that's on, is moved a frame on once the flight is there, and stays there.
    Playback starts over at the end, and until 25 December 2026 a flight longer than the timeline (10 s in a new file)
    went on recording over its own start: the replay was neither lap's flight."""
    options = scene.flight_options
    if physics.recording is None and not (options.record_camera and world_origin.recorded_camera(scene)):
        return
    after = scene.frame_current + 1
    if scene.frame_end < after:
        scene.frame_end = after
    if scene.use_preview_range and scene.frame_preview_end < after:
        scene.frame_preview_end = after


def ends_the_flight(handler):
    """handler, one of the flight's (FLIGHT_HANDLERS), its error kept for the flight's next tick to raise, which lands
    the drone and says so. Blender only prints a handler's error, and calls it again at the next frame: until 25
    December 2026 the drone stood still without a word, the flight still on."""
    @functools.wraps(handler)
    def kept(scene):
        flown = core_flight.current
        if flown is not None and flown.failed is None:
            try:
                handler(scene)
            except Exception as error:
                flown.failed = error
    return kept


@ends_the_flight
def fly_frame(scene):
    """Fly the core's drone (core_flight.current) into the new frame, before it's evaluated: the time since the last
    frame, by the controller's raw axes as the last tick read them, the selection measured as the add-on measures it,
    and its pose put on the rig as the core shows it at the frame's time (between its 0.01 s steps). A frame at a time,
    not a tick at a time: the 0.01 s ticks and the 1/60 s frames beat, and the pose a tick wrote moved the drone 10 or
    20 ms of flight a frame, unevenly (a flight's moves from frame to frame were half or twice the one before). Once a
    frame: Blender runs the frame change handlers again for a frame it renders. Not before the flight's first tick,
    which starts its clock (FlightFeatures.start_clock()).

    The time to the nanosecond: a frame a step long in float noise (0.01 less 2e-18, from subtracting perf_counter()
    readings) left the core's step for the next frame.

    Recording the inputs (Record), a frame is the recording's 1 / fps, as its replay steps them, and only one from the
    frame before is flight: a jump of the timeline isn't."""
    flown, recording = core_flight.current, physics.recording
    if flown is None:
        return
    # (before the first tick too: frames may be played before it)
    make_room(scene)
    if flown.frame_time is None or scene.frame_current == physics.frame:
        return
    stepped = scene.frame_current == physics.frame + 1
    physics.frame = scene.frame_current
    now = time.perf_counter()
    dt = min(now - flown.frame_time, MAX_FRAME_INTERVAL)
    flown.frame_time = now
    if recording is not None:
        if not stepped:
            return
        dt = recording.dt
    dt = round(dt, 9)
    flown.ride(drone_obj)
    flown.edited(drone_obj)
    selected = held_selection()
    # (a map whose world loops, or a Mandelbrot floor's world: the add-on loops it, not the core)
    on_map = core_flight.host_loops(scene, selected)
    # (held at the scale's limits where the add-on can't loop it now)
    hold = flown.features.held_limits(selected) if on_map else None
    flown.frame(flown.axes, dt, core_flight.Surroundings(flown.features, selected, anchored_map(selected)), on_map,
                hold, flown.features.held_controls(dt))
    if recording is not None:
        flown.record(recording, physics.frame, hud.recorded())
    flown.write(drone_obj, drone_camera)
    # The maps' own moves, before the frame is drawn: no frame shows the drone past a loop the map hasn't made yet
    flown.features.map_moves(on_map)
    flown.features.scale_lens_clip_objects()


@ends_the_flight
def stay_beside(scene):
    """After every evaluation of the scene in flight, a frame's or one a hand's move of an object asked for: a drone the
    selected object moved over is drawn on the side of it that it was on (core_flight.CoreDrone.stay_beside()). Blender
    evaluates the scene once more before it draws where that moved the drone, and only then."""
    flown = core_flight.current
    if flown is not None and flown.frame_time is not None:
        selected = held_selection()
        flown.stay_beside(drone_obj, core_flight.Surroundings(flown.features, selected, anchored_map(selected)))


# What a flight has Blender call, by the handler list it's in (airborne.Flight)
FLIGHT_HANDLERS = (("frame_change_pre", fly_frame), ("frame_change_post", stay_beside),
                   ("depsgraph_update_post", stay_beside))


def set_flight_handlers(on):
    """The flight's handlers put in Blender's lists, or taken out"""
    for name, handler in FLIGHT_HANDLERS:
        handlers = getattr(bpy.app.handlers, name)
        if on and handler not in handlers:
            handlers.append(handler)
        elif not on and handler in handlers:
            handlers.remove(handler)


def rig_moved(s, offset):
    """The add-on's world relabeled under the drone, every point p now s * p + offset (a map's loop or recenter: a jump,
    not flight): the core's drone relabeled alike (CoreDrone.relabel()) and put on the rig at once, so what's read next
    (the Drone object's scale, the camera) is the drone after it"""
    flown = core_flight.current
    flown.relabel(s, offset)
    flown.write(drone_obj, drone_camera)


def move_drone(move):
    """Move the drone by move (world units, a sequence): a map's jump under it (a recenter, a loop's move back)"""
    rig_moved(1.0, move)


def can_fly(report=None):
    """Whether there's a core to fly by: False, after reporting it, when it isn't installed for this platform, or is
    too old"""
    why = None
    if not physics.available():
        why = "Eternal Tide core not installed for this platform: can't fly"
    elif core_flight.native() is None:
        why = "The installed Eternal Tide core has no flight for Blender (0.33.0 or later has): can't fly"
    if why is not None:
        if report is not None:
            report({'ERROR'}, why)
        return False
    return True


def start_physics(context, report=None):
    """Get the drone's physics ready for a flight, at its start (prepare_flight(), and the flight harness): the drone
    goes on from where the last flight or replay left it (physics.py), recorded from there with Record on. Returns
    False if it can't (can_fly())."""
    if not can_fly(report):
        return False
    scene = context.scene
    physics.take_over(drone_obj, scene, context.evaluated_depsgraph_get(), scene.flight_options.record)
    make_room(scene)
    return True


class FlightFeatures:
    """What the Fly operator does while flying, as methods of the operator (operators.ER_OT_Fly)"""
    _click_bool = True
    _max_scale = scaling_settings.DEFAULT_MAX_SCALE
    _world_bvh = None
    # The scene's Earths, which know their own meters (sphere.meters_log2())
    _earths = ()
    # The readouts the add-on last measured, and when (host_readings())
    _host_readings = (None, {})

    def tick(self, context):
        """Every 0.01 s on the modal timer: the controller read (the operator's read_controls()), the add-on's part of the
        flight done (fly_tick(); the core flies the drone at the frames, fly_frame()), and the propellers' sound
        updated."""
        dict_controls_raw, controller_axes = self.read_controls()
        self.fly_tick(context, dict_controls_raw, controller_axes)
        self.update_sound(context)

    def fly_tick(self, context, dict_controls_raw, controller_axes):
        """Everything a tick does with the controls (dict_controls_raw, each control's stick position as mapped from
        the controller's axes, controller_axes): the controls converted to what they do, for the HUD, the click and the
        sound, and the controller's raw axes kept for the core's next frame (fly_frame(): the core flies a frame at a
        time), the click and Select Nearest, the selection and its scaling configs, Keep Drone at Origin, Record Camera,
        an Earth of 3D tiles' valley level, the HUD's gimbals, horizon, velocity marker and readouts, and the maps'
        builds round the drone"""
        global dict_controls
        global selected_obj
        global selected_obj_bool
        scene = context.scene
        dict_controls = controls.convert(dict_controls_raw, scene)
        self.keep_scale_limits(scene.control_settings)

        flown = core_flight.current
        if flown.failed is not None:
            raise flown.failed
        if flown.frame_time is None:
            self.start_clock(scene)
        flown.ride(drone_obj)
        flown.edited(drone_obj)

        self.drone_ui(context, controller_axes)
        self.click(context)
        self.select_nearest()
        previous = selected_obj
        selected_obj = self.get_selected_object()
        selected_obj_bool = selected_obj and not self.is_drone_part(selected_obj)
        flown.axes = list(controller_axes)
        # A new selection has had its scaling config applied (or default_config, let go): the core's flight is made
        # from the settings again at its next frame
        if selected_obj != previous:
            flown.stale = True

        # (The scene's settings are made into the core's flight at its frames: a change it can't fly is said here)
        if flown.error is not None and flown.error != flown.error_said:
            self.report({'WARNING'}, f"The settings changed to ones the drone can't fly by ({flown.error}): flying by "
                                     f"the last ones")
        flown.error_said = flown.error

        record_camera = scene.flight_options.record_camera
        record_obj = world_origin.recorded_camera(scene)
        current_frame = scene.frame_current
        # (its move of the world relabels the core's drone: move_world_origin())
        self.keep_drone_at_origin()
        self.record_camera(record_camera, record_obj, current_frame)

        # The Earth's valley level around the drone, which auto scale measures its height over (the core, through
        # Surroundings: sphere.surface_vector())
        for obj in self.sphere_maps():
            if sphere.is_sphere(obj):
                sphere.follow_base(obj, get_camera_matrix().translation)

        self.horizon_ui()
        velocity.set_shown(scene.control_settings.velocity)
        shown, unit = hud.shown_lines(scene), self.get_unit_log2()
        readings = flown.readings(shown, unit)
        if readings is not None:
            hud.set_readings({**readings, **self.host_readings(shown, unit)})

        # Last, with the camera where the core left it: the maps' builds round it
        self.settle_maps()

    def keep_scale_limits(self, control_settings):
        """min_scale and max_scale as the tick finds them, within the add-on's own limits, and the loop factor at most
        their ratio, so a loop never lands past the other limit"""
        global min_scale
        min_scale = max(scaling_settings.DEFAULT_MIN_SCALE, control_settings.min_scale)
        min_scale = min(min_scale, scaling_settings.DEFAULT_MAX_SCALE)

        self._max_scale = min(scaling_settings.DEFAULT_MAX_SCALE, control_settings.max_scale)
        self._max_scale = max(self._max_scale, scaling_settings.DEFAULT_MIN_SCALE)

        max_loop_factor = self._max_scale / min_scale
        if control_settings.loop_factor > max_loop_factor:
            control_settings.loop_factor = max_loop_factor

    def start_core_flight(self, context):
        """Make the core's drone (core_flight.CoreDrone), where the rig has the drone now, for the ticks and frames to
        fly. Returns False, after reporting it, when the scene's settings make no flight."""
        # (An earlier one let go first: while there is one, get_camera_matrix() is its camera, not the rig's)
        core_flight.stop()
        drone = core_flight.CoreDrone(core_flight.native(), self, drone_obj, drone_camera, get_camera_matrix())
        if drone.scene is None:
            self.report({'ERROR'}, f"Can't fly by the scene's settings: {drone.error}")
            return False
        core_flight.current = drone
        return True

    def start_clock(self, scene):
        """The flight's first tick: its time and its frames are counted from here, and a recording none of whose frames
        has been flown starts here too"""
        flown = core_flight.current
        flown.frame_time, flown.stale = time.perf_counter(), True
        physics.frame = scene.frame_current
        if physics.recording is not None and not physics.recording.flown():
            physics.recording.restart(flown.local, scene.frame_current)

    def host_readings(self, shown, unit):
        """The HUD's readouts (those shown, by name; unit: log2 of the meters a Blender unit is) that are the add-on's
        to measure, every odometer.PERIOD frames. Scale, the camera's, and Altitude (get_altitude()) with nothing
        selected, where the core's is over its own world's Z = 0 and the add-on's over a sphere or surface map's
        ground, or the scene's first Z = 0, and over a sphere map (an Earth of 3D tiles: their nearest ground)."""
        measured, readings = self._host_readings
        key = tuple(shown), bpy.context.scene.frame_current // odometer.PERIOD, selected_obj_bool
        if key == measured:
            return readings
        camera_matrix, readings = get_camera_matrix(), {}
        if "Scale" in shown:
            readings["Scale"] = self.get_true_scale_log2() * math.log10(2.0)
        on_sphere = isinstance(selected_obj, bpy.types.Object) and sphere.is_sphere(selected_obj)
        if "Altitude" in shown and (not selected_obj_bool or on_sphere):
            readings["Altitude"] = self.get_altitude(camera_matrix.translation, unit)
        self._host_readings = key, readings
        return readings

    def held_controls(self, dt):
        """The controls held at rest for the core's next frame of dt seconds: the Camera control where it would take the
        camera's own size out of its limits (camera_limits()). A float64 host needs none, so the core has none."""
        factor = dict_controls.get("camera", 1.0) ** dt
        least, most = self.camera_limits()
        out = (factor < 1.0 and min(drone_camera.scale) * factor < least
               or factor > 1.0 and max(drone_camera.scale) * factor > most)
        return {"camera": 0.0} if out else {}

    def map_moves(self, on_map):
        """After each of the core's frames (fly_frame()), the maps' own moves, the drone's part of each relabeling the
        core's drone (rig_moved()). With a map whose world loops selected, or anything over a Mandelbrot floor (on_map:
        core_flight.host_loops(); the core's scene loop is off there), its loops once the drone's scale is past the
        limits (loop_to_limits(): the core's float64 flight is never held at them, as Godot's host flies a map); then
        the recenters of endless, sphere and surface maps (recenter_endless())."""
        before = get_camera_matrix()
        if on_map:
            self.loop_to_limits()
        self.recenter_endless()
        # (or this frame is drawn with the maps' levels still where the drone had them before the move, a loop's size
        # off: the next tick, which settles them too, comes after it)
        if get_camera_matrix() != before:
            self.settle_maps()

    def held_limits(self, selected):
        """On a map whose world loops (core_flight.host_loops()), before each of the core's frames: where the add-on
        can't loop the drone now, the limits the core holds it at (core_flight.CoreDrone.flight()): (the least scale, or
        None where a dive loops; the most, or None where a climb loops), or None for neither. Held at both with Loop
        off; at the least where a sphere with 3D tiles has no detail deeper (its loop_factor() 1) or the surface is out
        of sight (surface_out_of_sight(), measured only within a loop of the least scale: it only matters there, and
        it's a measure of the map a frame); at the most where a sphere or surface map can't climb. At such a map's top
        (a sphere's globe, a surface map's mesh at its own size) there's nothing coarser to climb into, so there the
        drone grows freely past max_scale, to see the whole globe from as far as it likes, up to the add-on's own most
        (DEFAULT_MAX_SCALE). Without the limits the core's float64 drone, never held on a map, scaled on past Blender's
        float32: flying away, auto scale grows the drone with its distance, and its speed with it, so both grow
        exponentially (a scale of 7e17 in half a minute at full throttle)."""
        settings = bpy.context.scene.control_settings
        loop_factor = settings.loop_factor
        anchored = anchored_map(selected) if isinstance(selected, bpy.types.Object) else None
        if not (settings.loop and loop_factor > 1.0 and selected is not None):
            least, most = min_scale, self._max_scale
        elif anchored is None:
            # An endless map, or anything over a Mandelbrot floor: it loops at any scale, both ways
            return None
        else:
            least = most = None
            if anchored.loop_factor(selected, loop_factor) == 1.0:
                least = min_scale
            elif min(drone_obj.scale) < self.least_drone_scale() * loop_factor and self.surface_out_of_sight():
                least = min_scale
            if anchored.loop_factor(selected, 1.0 / loop_factor) == 1.0:
                most = self._max_scale
        if anchored is not None and anchored.at_top(selected):
            most = scaling_settings.DEFAULT_MAX_SCALE
        return None if least is None and most is None else (least, most)

    def least_drone_scale(self):
        """The least scale the drone is held at, or loops at: min_scale, raised with Maintain Ratio so the clip start
        stays at the default's share of it at the Drone_Camera's own size"""
        default_clip_start = bpy.context.scene.control_settings.default_clip_start
        if (bpy.context.scene.control_settings.maintain_ratio
                and min_scale < scaling_settings.DEFAULT_MIN_SCALE / default_clip_start):
            return max(min_scale, min_scale / min(drone_camera.scale) / default_clip_start)
        return min_scale

    def drone_ui(self, context, controller_axes):
        """Read the sticks' positions for the HUD's gimbals (hud.py), drawn with the next redraw"""
        hud.set_axes(gamepad.read_gimbal_inputs(controller_axes, self._flight.gamepad))

    def click(self, context):
        if dict_controls["click"] > 0.0:
            if not self._click_bool:
                self._click_bool = True

                if bpy.context.active_object:
                    bpy.ops.object.mode_set(mode='OBJECT')
                self.click_center_of_viewport(context)
                # A Mandelbrot floor's plane isn't drawn (the floor is, in its place), so the click can't hit it, and a
                # sphere map is drawn on no mesh at all
                mandelbrot.select_floor_if_looking_at_it(bpy.context.scene, drone_camera)
                sphere.select_if_looking_at_it(bpy.context.scene, drone_camera)

                selected_obj = self.get_selected_object()

                # An object can name another to select in its place with a "scaling_target" custom property. Auto
                # scale, loop and wrap measure from the selected object's origin, so parts that move, like patches of a
                # map that follow the drone, select a still object at the map's center, which holds the config.
                target = selected_obj.get("scaling_target")
                if isinstance(target, bpy.types.Object) and target.name in bpy.context.view_layer.objects:
                    target.select_set(True)
                    bpy.context.view_layer.objects.active = target
                    selected_obj = target

                scaling_config = selected_obj.get("scaling_config")
                if scaling_config:
                    self.set_scaling_config(scaling_config, selected_obj.name)

        elif self._click_bool:
            self._click_bool = False

            auto_deselect = bpy.context.scene.control_settings.auto_deselect
            if auto_deselect:
                self.select_nothing()

                default_config = bpy.data.texts.get("default_config")
                if default_config:
                    self.set_scaling_config(default_config, default_config.name)

    # Select Nearest: how often the nearest object is looked for (s), and how much nearer than the selected one another
    # has to be to take over (a share of the selected one's distance: two objects about as near don't trade it back and
    # forth)
    NEAREST_EVERY = 0.1
    NEAREST_MARGIN = 0.1
    _nearest_at = None

    def select_nearest(self):
        """Select Nearest (control_settings.select_nearest): every NEAREST_EVERY s, the object nearest the drone camera
        (its surface: get_selected_object_diff_vector() with mesh, as auto scale's To Mesh measures) selected as a click
        on it selects it, its scaling target in its place and its scaling config applied, once it's NEAREST_MARGIN
        nearer than the selected object. The candidates are what a click could select (visible, selectable, not the
        drone's); each is measured only while its bounding sphere is nearer than the nearest surface found yet (on 700
        objects, 2 ms each look). A clicked object gives way to a nearer one likewise; Click Override's object stays
        selected."""
        settings = bpy.context.scene.control_settings
        if not settings.select_nearest or settings.selected_obj:
            self._nearest_at = None
            return
        now = time.perf_counter()
        if self._nearest_at is not None and now - self._nearest_at < self.NEAREST_EVERY:
            return
        self._nearest_at = now
        camera = get_camera_matrix().translation
        # The sphere and surface maps are measured to their surface in any case (their meshes aren't it); the drone's
        # parts never
        scene = bpy.context.scene
        anchored = set(sphere.sphere_objects(scene) + surface.surface_objects(scene))
        skipped = anchored | {drone_obj, drone_camera, clip_end_obj}
        candidates = [(0.0, obj) for obj in anchored if not obj.hide_select and obj.visible_get()]
        for obj in bpy.context.view_layer.objects:
            if obj in skipped or obj.hide_select or not obj.visible_get():
                continue
            if fractal.is_fractal(obj):
                # An endless fractal's shapes are drawn around the drone, whatever its own mesh
                candidates.append((0.0, obj))
            elif obj.type == 'MESH':
                # Its bounding box's sphere: a quarter the time of the box's own corners (2 ms for 700 objects)
                box, matrix = obj.bound_box, obj.matrix_world
                low, high = mathutils.Vector(box[0]), mathutils.Vector(box[6])
                center = matrix @ ((low + high) * 0.5)
                radius = (high - low).length * 0.5 * max(column.length for column in matrix.to_3x3().col)
                candidates.append((max((center - camera).length - radius, 0.0), obj))
        candidates.sort(key=lambda c: c[0])
        best, best_distance = None, math.inf
        for box, obj in candidates:
            if box > best_distance:
                break
            distance = self.get_selected_object_diff_vector(obj, mesh=True).length
            if distance < best_distance:
                best, best_distance = obj, distance
        if best is None:
            return
        # The object a click on it would select (its scaling target)
        target = best.get("scaling_target")
        if isinstance(target, bpy.types.Object) and target.name in bpy.context.view_layer.objects:
            best = target
        current = self.get_selected_object()
        if best == current:
            return
        if current is not None and not self.is_drone_part(current):
            held = self.get_selected_object_diff_vector(current, mesh=True).length
            if not best_distance < (1.0 - self.NEAREST_MARGIN) * held:
                return
        for obj in bpy.context.selected_objects:
            obj.select_set(False)
        best.select_set(True)
        bpy.context.view_layer.objects.active = best
        scaling_config = best.get("scaling_config")
        if scaling_config:
            self.set_scaling_config(scaling_config, best.name)

    def select_nothing(self):
        """Deselect everything, the active object too. get_selected_object() then falls back to the drone camera, a
        drone part, which everything that follows a selected object takes as nothing selected: its origin is the
        camera's, so zoom and the lens clip measure from the same point. With no object selected, none is drawn
        selected or shown in the Properties editor."""
        for obj in bpy.context.selected_objects:
            obj.select_set(False)
        bpy.context.view_layer.objects.active = None

    def click_center_of_viewport(self, context):
        """Select what's under the middle of the view, never a part of the drone. view3d.select picks the nearest
        selectable object within a few pixels, so the camera, or a Drone left unhidden, could win the click. They're
        made unselectable just for the pick, and kept selectable otherwise, since the user may select one by hand. A
        click on nothing selects nothing (select_nothing())."""
        parts = [obj for obj in (drone_obj, drone_camera, clip_end_obj) if obj]
        selectable = [obj.hide_select for obj in parts]
        for obj in parts:
            if obj.name in bpy.context.view_layer.objects:
                obj.select_set(False)
            obj.hide_select = True
        try:
            self.select_center(context)
        finally:
            for obj, hide_select in zip(parts, selectable):
                obj.hide_select = hide_select
        if not bpy.context.selected_objects:
            self.select_nothing()

    def select_center(self, context):
        """A click in the middle of the view that's flown in. (Until 25 December 2026 it was the window's first 3D view,
        which with two of them could be the other one.)"""
        view = solid_sky.flying_view(context.scene)
        if view is None:
            return
        window, area = view
        # (the last: a quad view's perspective is)
        region = [region for region in area.regions if region.type == 'WINDOW'][-1]
        with context.temp_override(window=window, area=area, region=region):
            bpy.ops.view3d.select(location=(region.width // 2, region.height // 2), deselect_all=True)

    def get_selected_object(self):
        selected_obj_name = bpy.context.scene.control_settings.selected_obj
        selected_obj = bpy.context.scene.objects.get(selected_obj_name)

        if not selected_obj:
            selected_obj = bpy.context.active_object
            # H leaves the object it hides the active one. A map is let go of then; any other still leads the drone (a
            # hidden empty can be a scaling_target).
            if selected_obj and (anchored_map(selected_obj) is not None or mandelbrot.CENTER in selected_obj) \
                    and not map_objects.in_view(selected_obj):
                selected_obj = None
        if not selected_obj:
            selected_obj = drone_camera

        return selected_obj

    def set_scaling_config(self, config, source_name):
        """Apply a scaling config stored as a Text datablock or a JSON string. Only the keys present are applied, so a
        config can override just a few settings. Invalid JSON or values are reported and skipped."""
        try:
            config_json = json.loads(scaling_config_text(config) if isinstance(config, bpy.types.Text) else config)
        except (TypeError, ValueError) as error:
            self.report({'WARNING'}, f"Scaling config on {source_name} isn't valid JSON: {error}")
            return

        if not isinstance(config_json, dict):
            self.report({'WARNING'}, f"Scaling config on {source_name} isn't a JSON object")
            return

        # Tells a missing key, which leaves the setting alone, apart from null
        missing = object()

        params = bpy.context.scene.control_settings
        for prop, path in SCALING_CONFIG_PATHS.items():
            value = config_json
            for key in path:
                value = value.get(key, missing) if isinstance(value, dict) else missing

            if value is missing:
                continue

            if value is None:
                if prop in SCALING_CONFIG_NULLABLE:
                    setattr(params, SCALING_CONFIG_NULLABLE[prop], False)
                continue

            try:
                if prop in SCALING_CONFIG_DEGREES:
                    value = [math.radians(angle) for angle in value]
                setattr(params, prop, value)
                if prop in SCALING_CONFIG_NULLABLE:
                    setattr(params, SCALING_CONFIG_NULLABLE[prop], True)
            except (TypeError, ValueError) as error:
                self.report({'WARNING'}, f"Scaling config on {source_name}: ignored {'.'.join(path)} ({error})")

    def is_drone_part(self, obj):
        return obj in [drone_obj, drone_camera, clip_end_obj]

    def get_selected_object_diff_vector(self, selected_obj, mesh=None):
        """From the drone camera to the selected object's origin, or with mesh, to the closest point on its surface.
        mesh defaults to auto scale's Mesh setting."""
        camera_location = get_camera_matrix().translation

        if mesh is None:
            mesh = bpy.context.scene.control_settings.auto_scale_mesh
        anchored = anchored_map(selected_obj)
        if anchored is not None:
            # A sphere map has no origin to measure to (its object's origin is the anchor's point, which moves, and its
            # center can be any distance away), mesh mode or not: the nearest point of its surface, straight below,
            # which is also the way to its center for tidal lock and the horizon. A surface map's likewise (its mesh is
            # 2^n times its size).
            obj_location = camera_location + mathutils.Vector(anchored.surface_vector(selected_obj, camera_location))
        elif mesh and isinstance(selected_obj, bpy.types.Object) and fractal.is_fractal(selected_obj):
            # An endless fractal has no mesh of its own: the closest point on the shapes it draws around the drone
            obj_location = fractal.closest_point(selected_obj, camera_location)
        elif mesh and not self.is_drone_part(selected_obj):
            obj_location = self.get_closest_point_on_mesh(selected_obj, camera_location)
        elif isinstance(selected_obj, mathutils.Vector):
            obj_location = selected_obj
        elif selected_obj != drone_obj and self.is_drone_part(selected_obj):
            # The drone's other parts ride on its camera, and their matrix_world is as stale as drone_camera's, so
            # they're measured from where the camera was then (see get_camera_matrix())
            return selected_obj.matrix_world.translation - drone_camera.matrix_world.translation
        else:
            obj_location = selected_obj.matrix_world.translation

        diff_vector = obj_location - camera_location

        return diff_vector

    def get_closest_point_on_mesh(self, selected_obj, camera_location):
        """Return the world-space point on selected_obj's surface closest to camera_location.

        The point can lie anywhere on a face or along an edge, not only on a vertex. Uses the evaluated mesh (modifiers
        applied). Non-mesh objects, meshes without vertices and disabled ones (evaluated_mesh()) return their origin.
        """
        if isinstance(selected_obj, mathutils.Vector):
            return selected_obj.copy()

        matrix_world = selected_obj.matrix_world
        origin = matrix_world.translation.copy()
        obj_eval = evaluated_mesh(selected_obj)
        if obj_eval is None:
            return origin
        mesh = obj_eval.data

        linear = matrix_world.to_3x3()
        if not mesh.polygons:
            return self.get_closest_point_on_edges(mesh, linear, origin, camera_location)

        # Local space distances only match world space distances when the scale is uniform (and not sheared)
        gram = linear.transposed() @ linear
        uniform_scale = all(abs(gram[i][j] - (gram[0][0] if i == j else 0.0)) <= 1e-5 * gram[0][0] for i in range(3) for j in range(3))

        if uniform_scale:
            # Blender caches a BVH tree on the evaluated mesh, so this stays fast on dense meshes
            local_location = matrix_world.inverted_safe() @ camera_location
            _found, local_point, _normal, _index = obj_eval.closest_point_on_mesh(local_location)
            return matrix_world @ local_point

        closest_point = self.get_world_bvh(selected_obj, mesh, linear).find_nearest(camera_location - origin)[0]
        return origin + closest_point

    def get_closest_point_on_edges(self, mesh, linear, origin, camera_location):
        """Closest point on any edge or vertex of a mesh that has no faces."""
        coords = self.get_mesh_coords(mesh, linear) + np.array(origin)
        camera = np.array(camera_location)

        edge_verts = np.empty(len(mesh.edges) * 2, dtype=np.int32)
        mesh.edges.foreach_get("vertices", edge_verts)
        edge_start = coords[edge_verts[0::2]]
        edge_vector = coords[edge_verts[1::2]] - edge_start
        edge_length_sq = (edge_vector * edge_vector).sum(axis=1)
        edge_t = ((camera - edge_start) * edge_vector).sum(axis=1) / np.where(edge_length_sq > 0.0, edge_length_sq, 1.0)
        edge_points = edge_start + edge_vector * np.clip(edge_t, 0.0, 1.0)[:, None]

        candidates = np.vstack((coords, edge_points))
        closest = candidates[np.argmin(((candidates - camera) ** 2).sum(axis=1))]

        return mathutils.Vector(closest)

    def get_world_bvh(self, selected_obj, mesh, linear):
        """BVH tree of the mesh's faces in world rotation and scale, but not translation, so keep_drone_at_origin moving
        the object doesn't force a rebuild. Rebuilt when the object, its rotation/scale or its vertex/face count changes."""
        key = (selected_obj.name, tuple(tuple(row) for row in linear), len(mesh.vertices), len(mesh.polygons))
        if not self._world_bvh or self._world_bvh[0] != key:
            triangles = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
            mesh.loop_triangles.foreach_get("vertices", triangles)
            coords = self.get_mesh_coords(mesh, linear)
            bvh = BVHTree.FromPolygons(coords.tolist(), triangles.reshape(-1, 3).tolist(), all_triangles=True)
            self._world_bvh = (key, bvh)

        return self._world_bvh[1]

    def get_mesh_coords(self, mesh, linear):
        """Vertex positions as an (n, 3) array, transformed by the 3x3 matrix linear."""
        coords = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", coords)

        return coords.reshape(-1, 3) @ np.array(linear).T

    def get_split_axes_settings(self):
        """Auto scale's Split Axes settings: None when Split Axes is off, otherwise (which of X, Y and Z are on, the
        rotation of those axes)"""
        control_settings = bpy.context.scene.control_settings
        if not control_settings.auto_scale_split_axes:
            return None
        axes = tuple(getattr(control_settings, f"auto_scale_{axis}") for axis in "xyz")
        return axes, tuple(control_settings.auto_scale_rotation)

    def get_split_axes_vector(self, diff_vector):
        """diff_vector as auto scale measures distance by it: all of it, or with Split Axes, just its part along the
        chosen axes, in world space: from the drone camera to the closest point on the line (two axes) or plane (one
        axis) through the target they measure to."""
        settings = self.get_split_axes_settings()
        if settings is None:
            return diff_vector
        axes, rotation = settings

        # The X, Y and Z axes are the world axes turned by the rotation, so express the vector along them. A rotation's
        # inverse is its transpose.
        rotation = mathutils.Euler(rotation).to_matrix()
        axes_diff_vector = rotation.transposed() @ diff_vector

        return rotation @ mathutils.Vector([value if axis else 0.0 for value, axis in zip(axes_diff_vector, axes)])

    def get_selected_object_direction(self, selected_obj, mesh):
        """The way from the drone camera to the selected object that the horizon keeps level, with its own Mesh setting:
        get_selected_object_diff_vector(), except that a surface map with Mesh off is measured to its center (the mesh's
        origin, a torus's, as orbit and zoom pivot about; an endless plane has none: core_flight.map_pivot()). Its
        closest point steps from face to face across their edges, the bumpy turns Mesh off is for avoiding, and the diff
        vector measures to it with Mesh or not (as auto scale and gravity need). A unit vector then, since the center can
        be past float32's range. A sphere map's center is straight below anyway."""
        if not mesh and anchored_map(selected_obj) is surface and not surface.is_endless(selected_obj):
            camera = np.array(get_camera_matrix().translation, dtype=np.float64)
            vector = np.array(surface.center_vector(selected_obj, camera), dtype=np.float64)
            # Scaled down first, so its length doesn't overflow
            biggest = float(np.max(np.abs(vector)))
            if np.isfinite(biggest) and biggest > 0.0:
                vector = vector / biggest
                return mathutils.Vector(vector / np.linalg.norm(vector))
        return self.get_selected_object_diff_vector(selected_obj, mesh)

    def horizon_ui(self):
        """Level the HUD's horizon (horizon.py) with what's down (get_horizon_level()), or hide it while Horizon is off
        or nothing is down. At the end of the tick, so the next frame draws the newest measure."""
        level = self.get_horizon_level() if bpy.context.scene.control_settings.horizon else {}
        horizon.set_level(**level)
        # Orbit's pivot's mark, while orbit turns the drone about something selected (the HUD's Orbit Pivot): the point
        # the core turns it about
        orbiting = (dict_controls.get("orbit", 0.0) > 0.0 and selected_obj_bool
                    and bpy.context.scene.drone_hud.orbit_pivot)
        horizon.set_pivot(get_camera_matrix().translation + mathutils.Vector(self.get_pivot_vector(selected_obj))
                          if orbiting else None)

    def get_horizon_level(self):
        """What the horizon is level with, as horizon.set_level()'s arguments: nothing, a down direction, or a pivot
        point. With an object selected, toward it: its origin, or with Horizon's own Mesh, its closest surface point,
        along auto scale's Split Axes axes only, so over a floor split on Z it's straight down to the floor. Its own
        Mesh setting, apart from auto scale's, because on a faceted mesh the closest point's direction stays on one
        face's normal, then swings across the edge to the next one: auto scale can measure to a low-poly sphere's
        surface while the horizon stays level with its center. With nothing selected (as after Auto Deselect), the way
        the drone's gravity pulls. In zero gravity, nothing.

        The origin is sent as a point, and the HUD takes the direction to it from where the camera is in the frame it
        draws, which can be a frame past this tick. A closest surface point's direction, the face's normal, doesn't
        change as the camera slides along the face, so it's sent as a direction. A sphere or surface map's way down
        too (get_selected_object_direction(): its center, or with Mesh, its closest point), as its object's origin is
        the anchor's point, which follows the drone."""
        if selected_obj_bool:
            mesh = bpy.context.scene.control_settings.horizon_mesh
            diff_vector = self.get_selected_object_direction(selected_obj, mesh)
            down = self.get_split_axes_vector(diff_vector)
            if down.length > 0.0:
                if mesh or anchored_map(selected_obj) is not None:
                    return {"down": down}
                split_axes = self.get_split_axes_settings()
                axes, rotation = split_axes if split_axes else ((True, True, True), (0.0, 0.0, 0.0))
                return {"pivot": get_camera_matrix().translation + diff_vector, "pivot_axes": axes,
                        "pivot_rotation": rotation}

        strength = rig_gravity()
        if strength != 0.0:
            return {"down": drone_obj.matrix_world.to_3x3() @ mathutils.Vector((0.0, 0.0, strength))}
        return {}

    def get_ground(self):
        """What the Altitude readout measures to: the selected object, or with nothing selected, a sphere or surface
        map in view (they recenter and build around the drone then, too), so on the Earth it's the height over the
        ground between clicks, or None"""
        if selected_obj_bool:
            return selected_obj
        return next(iter(self.sphere_maps()), None)

    def get_unit_log2(self):
        """log2 of the meters a Blender unit is in the world the drone flies through: the Earth's, if there's one in
        view, otherwise the scene's, after its loops while the drone is in a world they went deeper into
        (loops_go_deeper(); see odometer.py)"""
        for obj in self._earths:
            meters = sphere.meters_log2(obj) if map_objects.in_view(obj) else None
            if meters is not None:
                return meters
        scene = bpy.context.scene
        return odometer.scene_unit_log2(scene, looped=loops_go_deeper(selected_obj, scene))

    def get_true_scale_log2(self):
        """The drone's true scale, as a log2: its camera's Blender scale in the world's meters"""
        camera_scale = get_camera_matrix().to_scale().z
        return (math.log2(camera_scale) if camera_scale > 0.0 else 0.0) + self.get_unit_log2()

    def get_altitude(self, camera_location, unit):
        """The drone's height in the world's meters, as (its log10, or None at 0, its sign): over what it falls toward
        (get_ground()), the distance auto scale measures to it (its Mesh and Split Axes settings, which each map's
        config sets for its ground: a floor's plane, a planet's surface), or with nothing there, its height over the
        world's Z = 0, Keep Drone at Origin's moves left out. On the Earth's 3D tiles, the distance to their nearest
        ground, which auto scale doesn't measure (it measures height alone, sphere.surface_vector())."""
        ground = self.get_ground()
        if ground is not None:
            if sphere.is_sphere(ground):
                diff_vector = mathutils.Vector(sphere.ground_vector(ground, camera_location))
            else:
                diff_vector = self.get_selected_object_diff_vector(ground)
            height, sign = self.get_split_axes_vector(diff_vector).length, 1
        else:
            z = camera_location.z + bpy.context.scene.drone_rig.world_offset[2]
            height, sign = abs(z), (1 if z >= 0.0 else -1)
        if height <= 0.0:
            return None, 1
        return math.log10(height) + unit * math.log10(2.0), sign

    mesh_crossing = staticmethod(mesh_crossing)
    evaluated_mesh = staticmethod(evaluated_mesh)

    def loop_to_limits(self):
        """On a map whose world loops (map_moves()): the drone's scale looped back within min_scale and max_scale, once
        it's past one of them, if Loop is on and the map can loop now. Where it can't, the core holds the drone at them
        itself (held_limits())."""
        control_settings = bpy.context.scene.control_settings
        loop_factor = control_settings.loop_factor
        least, most = self.least_drone_scale(), self._max_scale
        smallest, biggest = min(drone_obj.scale), max(drone_obj.scale)
        # (A parented drone's scale is read back from its parent's space, a rounding off: exactly at a limit, that looped
        # it up and down)
        slack = 1.0 + core_flight.ROUNDING
        below_min = smallest * slack < least
        if not (below_min or biggest > most * slack) or not (control_settings.loop and loop_factor > 1.0 and selected_obj_bool):
            return
        # As many loops as it takes to get within min_scale and max_scale. One isn't always enough, like after clicking
        # an object whose config sets a range far from the drone's scale. It always gets there, since the tick keeps
        # loop_factor at most max_scale / min_scale (keep_scale_limits()).
        if below_min:
            loops = math.ceil(math.log(least / smallest, loop_factor))
        else:
            loops = -math.ceil(math.log(biggest / most, loop_factor))
        factor = loop_factor ** loops
        # A sphere loops by powers of 2, and climbs no higher than its globe, nor with 3D tiles dives deeper than they
        # have detail: there it can't loop (1.0)
        anchored = anchored_map(selected_obj)
        if anchored is not None:
            factor = anchored.loop_factor(selected_obj, factor)
            # Nor dives with its surface past the clip end, out of sight at every level: a dive relabels the world 2^k
            # times deeper about the map's origin, so the drone's numbers grow by that, and scaled down by hand while
            # flying away from a sphere, it dived every two seconds, 5e18 units out in 40 s, and the drone's scale came
            # out 0
            if factor > 1.0 and self.surface_out_of_sight():
                factor = 1.0
        if factor != 1.0:
            self.loop_scale(factor)
            # A loop changes the map too, like an endless map's anchor, which its drivers read, and that's stale until
            # the depsgraph updates
            bpy.context.view_layer.update()

    def loop_scale(self, loop_factor):
        """Loop the drone by loop_factor about the point the selected object's world repeats around: a jump, not
        flight, and a relabeling of the world's meters (see odometer.py)"""
        # A sphere map loops about its object's origin, the anchor's point, by a power of 2 (sphere.loop_factor()): N
        # and the anchor scale with the drone, exactly. A climb first moves the anchor to the coarser lattice under the
        # drone, and the drone back by the move of the map's origin.
        # A surface map, the same about its anchor's point on the mesh.
        anchored = anchored_map(selected_obj)
        if anchored is not None:
            move = anchored.loop(selected_obj, loop_factor, get_camera_matrix().translation)
            if move is not None:
                move_drone([-x for x in move])
            self.scale_about(loop_factor, selected_obj.matrix_world.translation)
            odometer.relabel(bpy.context.scene, loop_factor)       # a sphere or surface map: loops_go_deeper()
            return

        # Loop around the point auto scale measures to: the closest surface point in mesh mode, otherwise the origin.
        # An endless map is the same after a loop about its origin wherever the drone is, since its anchor scales about
        # it too, exactly (see endless.py), so it's always that. About an endless fractal's closest point (mesh mode),
        # the anchor wouldn't have scaled with the drone.
        if endless.is_endless(selected_obj):
            loop_origin = selected_obj.matrix_world.translation.copy()
        else:
            loop_origin = get_camera_matrix().translation + self.get_selected_object_diff_vector(selected_obj)

        self.scale_about(loop_factor, loop_origin)
        if loops_go_deeper(selected_obj, bpy.context.scene):
            odometer.relabel(bpy.context.scene, loop_factor)

        # A Mandelbrot floor isn't self-similar, so the view stays the same through a loop only if the floor scales
        # with the drone, about the same point (see mandelbrot.py)
        mandelbrot.loop(bpy.context.scene, loop_factor, loop_origin)

        # An endless map's anchor (where its origin is in the endless lattice) scales with the loop too, exactly, and
        # the drone takes what's left over scaling it down
        if endless.is_endless(selected_obj):
            remainder = endless.scale_anchor(selected_obj, loop_factor, get_camera_matrix().translation)
            if remainder:
                self.move_drone_in(selected_obj, remainder)
            self.refresh_fractals(get_camera_matrix().translation)

    def scale_about(self, factor, origin):
        """The drone, its camera and clip planes scaled by factor about origin (a world point), in float64"""
        rig_moved(factor, np.array(origin, dtype=np.float64) * (1.0 - factor))

    def move_drone_in(self, obj, offset):
        """Move the drone by offset along an endless map's anchored axes (see endless.along_axes()), in obj's units"""
        move_drone(obj.matrix_world.to_3x3() @ endless.along_axes(obj, offset))

    def endless_maps(self):
        """The endless maps to keep the drone near the origin of: the selected object if it's one, or with nothing
        selected, every one in the scene (flying through a map without its config held)"""
        if selected_obj_bool:
            return [selected_obj] if endless.is_endless(selected_obj) else []
        return [obj for obj in bpy.context.scene.objects if endless.is_endless(obj)]

    def recenter_endless(self):
        """Keep the drone within a step of an endless map's origin, so its location never gets big enough for float32
        rounding to show: once it's further, move it back by whole steps and add them to the map's anchor, which keeps
        where it really is exactly (see endless.py). Like a wrap, but the map follows along, so it can grow without
        end."""
        recentered = False
        for obj in self.endless_maps():
            camera_before = get_camera_matrix().translation
            steps = endless.recenter_steps(obj, camera_before)
            if any(steps):
                step = float(obj[endless.PROPERTY]["step"])
                endless.shift_anchor(obj, steps)
                self.move_drone_in(obj, [-s * step for s in steps])
                recentered = True
                if fractal.is_fractal(obj):
                    move = obj.matrix_world.to_3x3() @ endless.along_axes(obj, [-s * step for s in steps])
                    fractal.refresh(obj, camera_before + move)
        # A sphere or surface map moves its anchor to the lattice point under the drone, and the drone back by the move
        # of the map's origin (sphere.recenter_move(), surface.recenter_move())
        for obj in self.sphere_maps():
            move = anchored_map(obj).recenter_move(obj, get_camera_matrix().translation)
            if move is not None:
                move_drone([-x for x in move])
                recentered = True
        if recentered:
            # The maps' anchors, which their drivers read, are stale until the depsgraph updates
            bpy.context.view_layer.update()

    def sphere_maps(self):
        """The sphere and surface maps to keep the drone near the anchor of: the selected object if it's one, or with
        nothing selected, every one in view"""
        if selected_obj_bool:
            return [selected_obj] if anchored_map(selected_obj) is not None else []
        scene = bpy.context.scene
        return [obj for obj in sphere.sphere_objects(scene) + surface.surface_objects(scene)
                if map_objects.in_view(obj)]

    def settle_maps(self):
        """The maps brought round the camera where it is now, at the tick's end and after a map's own move (map_moves()):
        the endless fractals' level objects (refresh_fractals()), and the sphere and surface maps' levels
        (settle_parts())"""
        camera_matrix = get_camera_matrix()
        self.refresh_fractals(camera_matrix.translation, camera_matrix)
        self.settle_parts(camera_matrix)

    def settle_parts(self, camera_matrix):
        """The surface maps' floors settled round the camera (surface.settle()), and the sphere and surface maps' 3D
        parts built, placed and sunk (parts.settle())"""
        for obj in self.sphere_maps():
            surface.settle(obj, camera_matrix.translation, start=False)
            if parts.is_parts(obj):
                parts.settle(obj, camera_matrix.translation, view=camera_matrix.to_3x3(), flying=True)

    def refresh_fractals(self, camera_location, camera_matrix=None):
        """Bring the endless fractals' level objects up to date for the drone camera at camera_location (see
        fractal.refresh()): the selected one, or every one with nothing selected, like recenter_endless(). At the end of
        the tick, with the camera's world matrix, also put what changed in place, and after a loop the eye with it
        (fractal.settle()); otherwise the eye moves once a frame (fractal.follow_eyes())."""
        for obj in self.endless_maps():
            if fractal.is_fractal(obj):
                fractal.refresh(obj, camera_location)
                if camera_matrix is not None:
                    fractal.settle(obj, camera_matrix)

    def get_pivot_vector(self, pivot):
        """From the drone camera to the point zoom and orbit scale and turn the drone about (world units, float64) with
        the object pivot selected: its origin, or a sphere or surface map's center (sphere.center_vector(),
        surface.center_vector()), since their object's origin is the anchor's point, which follows the drone. Near the
        ground, the Earth's center is millions of drone sizes away, so in float32 the pivot would be off by drone sizes.
        Where there's no center to go about, the point straight below (core_flight.map_pivot())."""
        camera = np.array(get_camera_matrix().translation, dtype=np.float64)
        anchored = anchored_map(pivot)
        if anchored is not None:
            return core_flight.map_pivot(anchored, pivot, camera)
        return np.array(pivot.matrix_world.translation, dtype=np.float64) - camera

    def camera_limits(self):
        """The least and the most the Drone_Camera's own scale is held at: min_scale and max_scale, the least raised
        with Maintain Ratio so the clip start stays at the default's share of it at the drone's scale"""
        default_clip_start = bpy.context.scene.control_settings.default_clip_start
        if (bpy.context.scene.control_settings.maintain_ratio
                and min_scale < scaling_settings.DEFAULT_MIN_SCALE / default_clip_start):
            drone_scale = min(drone_obj.matrix_world.to_scale())
            return max(min_scale, min_scale / drone_scale / default_clip_start), self._max_scale
        return min_scale, self._max_scale

    def surface_out_of_sight(self):
        """Whether the selected object (its surface, as auto scale measures it) is farther than the camera's clip end
        (world units: lens clip scaling keeps it so, see scale_lens_clip_objects())"""
        return self.get_selected_object_diff_vector(selected_obj).length > drone_camera.data.clip_end

    def scale_lens_clip_objects(self):
        if clip_end_obj:
            clip_end_obj_scale = drone_camera.data.clip_end * clip_end_ratio / (drone_camera.scale.z * drone_obj.matrix_world.to_scale().z)
            clip_end_obj.scale = (clip_end_obj_scale, clip_end_obj_scale, clip_end_obj_scale)

    def keep_drone_at_origin(self):
        keep_drone_at_origin = bpy.context.scene.control_settings.keep_drone_at_origin
        camera_location = get_camera_matrix().translation

        # Only once the camera is far enough from the origin, for its clip_start, that float32 rounding would show
        max_distance = ORIGIN_DISTANCE * drone_camera.data.clip_start
        if keep_drone_at_origin and camera_location.length > max_distance:
            move_world_origin(bpy.context.scene, camera_location)
            # The scene's objects moved through delta_location, and their matrix_world, which the tick goes on to
            # measure from, is stale until the depsgraph updates
            bpy.context.view_layer.update()

    def record_camera(self, record_camera, record_obj, current_frame):
        if record_camera and record_obj:
            camera_matrix = get_camera_matrix()
            # (without what Keep Drone at Origin moved it by, or its own delta: Blender adds that on top)
            record_obj.location = camera_matrix.translation - record_obj.delta_location
            record_obj.rotation_euler = camera_matrix.to_euler()
            record_obj.scale = camera_matrix.to_scale()

            record_obj.keyframe_insert(data_path="location", frame=current_frame)
            record_obj.keyframe_insert(data_path="rotation_euler", frame=current_frame)
            record_obj.keyframe_insert(data_path="scale", frame=current_frame)

            # (its place is in the world as far as Keep Drone at Origin has moved it)
            record_obj.drone_recording.world_offset = bpy.context.scene.drone_rig.world_offset
            record_obj.keyframe_insert(data_path=world_origin.OFFSET_PATH, frame=current_frame, group="World Offset")

            if record_obj.type == 'CAMERA':
                record_obj.data.lens = drone_camera.data.lens
                record_obj.data.clip_start = drone_camera.data.clip_start
                record_obj.data.clip_end = drone_camera.data.clip_end

                record_obj.data.keyframe_insert(data_path="lens", frame=current_frame)
                record_obj.data.keyframe_insert(data_path="clip_start", frame=current_frame)
                record_obj.data.keyframe_insert(data_path="clip_end", frame=current_frame)

    def find_drone(self, context):
        """Find the drone and its camera for a flight: False, after saying so, if the scene has none"""
        self.get_drone_objects(context)
        self.reset_objects()
        if drone_obj is None or drone_camera is None:
            self.report({'ERROR'}, "Click Add Drone first")
            return False
        return True

    def prepare_flight(self, context):
        """Get the drone found (find_drone()) ready to fly: the physics (start_physics()), the maps for where it starts,
        and the core's drone made there (start_core_flight()). False, after reporting why, if it can't fly."""
        world_origin.adopt_left_keys(context.scene)

        # The selection as a tick leaves it, for the core's first Scene and the first tick
        global selected_obj
        global selected_obj_bool
        selected_obj = self.get_selected_object()
        selected_obj_bool = bool(selected_obj) and not self.is_drone_part(selected_obj)

        if not start_physics(context, self.report):
            return False

        # Endless maps make up their random digits now, rather than in a hitch on the first loop. (The maps are found
        # first: a map put right at its settle loses objects (map_objects.repair()), and Blender crashes if they're
        # gone from under a loop over the scene's.)
        maps = [obj for obj in context.scene.objects if endless.is_endless(obj) or fractal.is_fractal(obj)
                or surface.is_surface(obj) or parts.is_parts(obj)]
        for obj in maps:
            if endless.is_endless(obj):
                endless.prepare(obj, drone_camera.matrix_world.translation)
            if fractal.is_fractal(obj):
                fractal.settle(obj, drone_camera.matrix_world)
                fractal.follow(obj, drone_camera.matrix_world)
            try:
                surface.settle(obj, drone_camera.matrix_world.translation)
                if parts.is_parts(obj):
                    parts.settle(obj, drone_camera.matrix_world.translation)
            except ValueError as error:
                # (such as a map that Tile Selected Object left when it failed halfway, until 25 December 2026)
                self.report({'ERROR'}, f"{error}. This map can't be flown: Remove Map, in the Maps panel, removes it")
                return False

        self._earths = [obj for obj in sphere.sphere_objects(context.scene) if sphere.meters_log2(obj) is not None]

        self.keep_scale_limits(context.scene.control_settings)
        return self.start_core_flight(context)

    def get_drone_objects(self, context):
        global drone_obj
        global drone_camera
        global clip_end_obj
        global clip_end_ratio
        global selected_obj
        global selected_obj_bool

        drone_obj = None
        drone_camera = None
        clip_end_obj = None
        clip_end_ratio = None
        selected_obj = None
        # With selected_obj, or the last flight's True outlives it into the next one
        selected_obj_bool = False

        drone_obj = context.scene.drone_rig.drone
        if drone_obj:
            for child in drone_obj.children:
                if child.type == 'CAMERA':
                    drone_camera = child

                    for child in drone_camera.children:
                        if child.name == 'clip_end':
                            clip_end_obj = child
                            clip_end_ratio = clip_end_obj.matrix_world.to_scale().z / drone_camera.data.clip_end
                    break

    def reset_objects(self):
        self._earths = ()
        self._host_readings = (None, {})
        core_flight.stop()


def scale_about_camera(factors):
    """The Drone object scaled along the world's axes by factors about the drone camera: in float64, from the object's
    own origin. (Not Matrix.Scale along each axis: it works out 1 + (factor - 1) in float32, which is off by 1% at a
    factor of 1e-6 and exactly 0 below about 3e-8, zeroing the drone's scale.)"""
    linear = np.diag(np.array(factors, dtype=np.float64))
    matrix = np.array(drone_obj.matrix_world, dtype=np.float64)
    location = matrix[:3, 3].copy()
    to_camera = np.array(get_camera_matrix().translation, dtype=np.float64) - location
    matrix[:3, :3] = linear @ matrix[:3, :3]
    matrix[:3, 3] = location + to_camera - linear @ to_camera
    drone_obj.matrix_world = Matrix(matrix.tolist())


# The Reset operators that move the drone are FlightFeatures too, for finding the drone and its clip marker
class ER_OT_ResetScale(FlightFeatures, bpy.types.Operator):
    """Restore the scale of the Drone object to 1."""
    bl_idname = "er.reset_scale"
    bl_label = "Reset Scale"
    
    def execute(self, context):
        self.get_drone_objects(context)

        if drone_obj:
            if drone_camera:
                inverse_scale = mathutils.Vector((
                    1.0 / drone_obj.scale.x if drone_obj.scale.x != 0 else 1.0,
                    1.0 / drone_obj.scale.y if drone_obj.scale.y != 0 else 1.0,
                    1.0 / drone_obj.scale.z if drone_obj.scale.z != 0 else 1.0
                ))

                scale_camera = bpy.context.scene.control_settings.scale_camera
                if not scale_camera:
                    drone_camera.scale *= drone_obj.scale.z

                scale_about_camera(inverse_scale)

                scale_lens_clip = bpy.context.scene.control_settings.scale_lens_clip
                if scale_lens_clip:
                    drone_camera.data.clip_start *= inverse_scale.z
                    drone_camera.data.clip_end *= inverse_scale.z

                # Mid-flight, the core's drone scaled alike, or its next frame would put the old scale back on the rig
                if core_flight.current is not None:
                    core_flight.current.rescaled(drone_obj, drone_camera)

                self.scale_lens_clip_objects()

            else:
                drone_obj.scale = (1, 1, 1)
                print("Drone_Camera not found, scale reset based on Drone origin.")

            # The HUD's Scale reads 1 again, whatever loops relabeled the world's meters by (see odometer.py)
            odometer.reset(context.scene)

            self.report({'INFO'}, "Scale reset!")

        return {'FINISHED'}

class ER_OT_ResetLocations(FlightFeatures, bpy.types.Operator):
    """Restore the original locations of the objects in your scene."""
    bl_idname = "er.reset_locations"
    bl_label = "Reset Locations"
    
    def execute(self, context):
        ER_OT_ResetScale.execute(self, context)

        world_origin.adopt_left_keys(context.scene)
        world_offset = context.scene.drone_rig.world_offset
        move_world_origin(context.scene, [-offset for offset in world_offset])

        self.report({'INFO'}, "Object locations reset!")
        return {'FINISHED'}

class ER_OT_ResetCamera(FlightFeatures, bpy.types.Operator):
    """Restore the scale of the Drone_Camera object to 1."""
    bl_idname = "er.reset_camera"
    bl_label = "Reset Scale"
    
    def execute(self, context):
        self.get_drone_objects(context)

        if drone_camera:
            scale_lens_clip_with_camera = bpy.context.scene.control_settings.scale_lens_clip_with_camera
            if scale_lens_clip_with_camera:
                lens_scale = 1 / drone_camera.scale.z
                drone_camera.data.clip_start *= lens_scale
                drone_camera.data.clip_end *= lens_scale

            drone_camera.scale = (1, 1, 1)
            self.scale_lens_clip_objects()

            self.report({'INFO'}, "Drone_Camera scale reset!")

        return {'FINISHED'}

class ER_OT_ResetLensClip(FlightFeatures, bpy.types.Operator):
    """Reset the clip start length to the inputted value multiplied by the scale of the Drone object. The clip end length will be scaled proportionally."""
    bl_idname = "er.reset_lens_clip"
    bl_label = "Reset Lens Clip"
    
    def execute(self, context):
        self.get_drone_objects(context)

        if drone_camera:
            default_clip_start = bpy.context.scene.control_settings.default_clip_start

            drone_camera.data.clip_start = default_clip_start * drone_camera.matrix_world.to_scale().z
            drone_camera.data.clip_end = drone_camera.data.clip_start * 100_000

            self.scale_lens_clip_objects()

            self.report({'INFO'}, "Lens Clip reset!")

        return {'FINISHED'}

class ER_OT_ResetMinScale(bpy.types.Operator):
    """Restore Min Scale to its default value."""
    bl_idname = "er.reset_min_scale"
    bl_label = "Reset Min Scale"

    def execute(self, context):
        context.scene.control_settings.min_scale = scaling_settings.DEFAULT_MIN_SCALE

        self.report({'INFO'}, "Min Scale reset!")
        return {'FINISHED'}

class ER_OT_ResetMaxScale(bpy.types.Operator):
    """Restore Max Scale to its default value."""
    bl_idname = "er.reset_max_scale"
    bl_label = "Reset Max Scale"

    def execute(self, context):
        context.scene.control_settings.max_scale = scaling_settings.DEFAULT_MAX_SCALE

        self.report({'INFO'}, "Max Scale reset!")
        return {'FINISHED'}
