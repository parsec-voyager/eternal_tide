"""The add-on's operators: Fly (the modal loop around flight.FlightFeatures), Add Drone, Bake Animation and
Store/Load Controls, with the drone rig and flight options settings groups and the add-on preferences Store Controls
keeps the controls' settings in."""
import traceback

import bpy

from . import controls
from . import flight
from . import hud_render
from . import physics
from . import rig
from . import sound
from . import world_origin

# The modal timer's interval, in seconds: one tick of flight each
TICK_INTERVAL = 0.01
# What Bake Animation names the camera it bakes the flight into
BAKED_CAMERA = "Baked Drone Camera"

# The controls' settings groups Store and Load Controls copy between the scene and the add-on preferences
STORED_GROUPS = ("control_axes", "control_settings", "stick_rates")


class DroneRig(bpy.types.PropertyGroup):
    """The scene's drone, its camera, and how far Keep Drone at Origin has moved the world (scene.drone_rig)"""
    drone: bpy.props.PointerProperty(
        name="Drone", description="The scene's drone, which Add Drone built", type=bpy.types.Object)
    camera: bpy.props.PointerProperty(
        name="Drone Camera", description="The drone's camera", type=bpy.types.Object)
    world_offset: bpy.props.FloatVectorProperty(
        name="World Offset",
        description="How far Keep Drone at Origin has moved the scene's objects. Reset Locations moves them back.",
        size=3, subtype='TRANSLATION', default=(0.0, 0.0, 0.0))


class FlightOptions(bpy.types.PropertyGroup):
    """Recording and sound settings (scene.flight_options)"""
    record: bpy.props.BoolProperty(
        name="Record", description="Record the flight's inputs as keyframes on the Drone. Playing the timeline "
                                   "replays them", default=False)
    record_camera: bpy.props.BoolProperty(
        name="Record Camera", description="Key Drone_Camera's transforms onto another camera every tick, for "
                                          "rendering", default=False)
    record_obj: bpy.props.StringProperty(
        name="Camera Object", description="The camera Record Camera keys", default="")
    volume: bpy.props.FloatProperty(
        name="Sound Volume", description="How loud the drone sounds", default=10.0, min=0.0, max=100.0,
        subtype='PERCENTAGE', precision=0)
    drone_sound: bpy.props.EnumProperty(
        name="Drone Sound", description="The sound the drone makes while flying",
        items=sound.ITEMS, default=sound.NO_SOUND)


# The settings groups, by the scene attribute each is kept under
SCENE_GROUPS = {"drone_rig": DroneRig, "flight_options": FlightOptions}


class EternalReturnPreferences(bpy.types.AddonPreferences):
    """The controls' settings as Store Controls last kept them, for Load Controls to give any scene"""
    bl_idname = __package__
    __annotations__ = {name: bpy.props.PointerProperty(type=controls.SCENE_GROUPS[name]) for name in STORED_GROUPS}

    def draw(self, context):
        self.layout.label(text="Store and Load in the Eternal Tide panel's Controls keep the controls' settings here")


class ER_OT_Fly(flight.FlightFeatures, bpy.types.Operator):
    """Fly the drone camera with the controller. Click again, or press Esc, to stop"""
    bl_idname = "er.fly"
    bl_label = "Fly"

    # What execute() set up, for cancel() to take down: on the instance once set, None until then
    _controller = None
    _timer = None
    _sound = None
    _sync_mode = None
    # Where the timeline ended before the flight (timeline_end())
    _timeline_end = None

    def read_controls(self):
        """The controller's axes, and each control's raw value from them. Through the controls module, so the flight
        harness's virtual controller (tools/flight_sim.py replaces controls.read_axes) takes effect."""
        axes = controls.read_axes(self._controller)
        return controls.map_controls(axes, bpy.context.scene), axes

    def update_sound(self, context):
        """The drone's sound follows the throttle: its thrust as a fraction of the Maximum Thrust"""
        if self._sound is None:
            return
        power = context.scene.control_settings.max_thrust
        throttle = abs(flight.dict_controls.get("throttle", 0.0)) / power if power > 0.0 else 0.0
        self._sound.update(throttle)

    def execute(self, context):
        window_manager = context.window_manager
        # The panel's button toggles: the running Fly operator sees the flag on its next event and stops itself
        if window_manager.er_fly_modal_running:
            window_manager.er_fly_modal_running = False
            return {'CANCELLED'}

        self._timeline_end = timeline_end(context.scene)
        if not self.prepare_flight(context):
            return {'CANCELLED'}

        controller = controls.get_controller(self.report)
        if controller is None:
            controls.quit_sdl()
            self.abandon_flight(context)
            return {'CANCELLED'}
        self._controller = controller
        self.start_flight(context, controller)

        # Every frame played, and simulated: none skipped to keep up with real time
        self._sync_mode = context.scene.sync_mode
        context.scene.sync_mode = 'NONE'

        self._sound = sound.PropellerSound()

        # animation_play() toggles playback, so only while stopped
        screen = context.screen
        if screen is not None and not screen.is_animation_playing:
            bpy.ops.screen.animation_play()

        self._timer = window_manager.event_timer_add(TICK_INTERVAL, window=context.window)
        window_manager.modal_handler_add(self)
        window_manager.er_fly_modal_running = True
        global _flying
        _flying = self
        return {'RUNNING_MODAL'}

    def modal(self, context, event):
        # An undo landed it (land_before_undo())
        if _flying is not self:
            return {'CANCELLED', 'PASS_THROUGH'}
        if not context.window_manager.er_fly_modal_running or event.type == 'ESC':
            self.land(context)
            return {'CANCELLED'}

        if event.type == 'TIMER':
            try:
                self.tick(context)
            except Exception:
                # An exception escaping modal() would end the operator without cancel(), leaving playback, the frame
                # handler, SDL and the sound running
                traceback.print_exc()
                self.report({'ERROR'}, "The drone stopped after an error. See the system console for details.")
                self.land(context)
                return {'CANCELLED'}

        # The pilot can still use Blender while flying
        return {'PASS_THROUGH'}

    def land(self, context):
        """Stop flying, and make the flight an undo step of its own: Ctrl+Z takes back the flight, recording and all,
        and nothing before it, and redo brings it back. (Until 25 December 2026 a flight was in no step: Ctrl+Z after
        landing deleted its recording for good, and took back what was done before the flight with it.)"""
        self.cancel(context)
        bpy.ops.ed.undo_push(message=self.bl_label)

    def cancel(self, context):
        """Stop flying. Blender calls this too, when a file loads or it quits: by itself, or on a flight an undo has
        just landed (land_before_undo())."""
        global _flying
        if _flying is not self:
            return
        _flying = None
        window_manager = context.window_manager
        window_manager.er_fly_modal_running = False
        if self._sync_mode is not None:
            context.scene.sync_mode = self._sync_mode
            self._sync_mode = None
        if self._timer is not None:
            window_manager.event_timer_remove(self._timer)
            self._timer = None
        screen = context.screen
        if screen is not None and screen.is_animation_playing:
            # Where playback is, not where it started: the flight goes on from there
            bpy.ops.screen.animation_cancel(restore_frame=False)

        self.end_flight(context)

        controls.close_controller(self._controller)
        self._controller = None
        controls.quit_sdl()
        if self._sound is not None:
            self._sound.stop()
            self._sound = None

        said = "Landed."
        if context.scene.flight_options.record:
            said += " The flight's inputs are keyed on the Drone: play the timeline to replay it."
        # (flight.make_room())
        end = timeline_end(context.scene)
        if end != self._timeline_end:
            said += f" It was longer than the timeline, which now ends at frame {end}."
        self.report({'INFO'}, said)


def timeline_end(scene):
    """The last frame playback plays"""
    return scene.frame_preview_end if scene.use_preview_range else scene.frame_end


# The Fly operator while it flies, else None
_flying = None


@bpy.app.handlers.persistent
def land_before_undo(_scene, _depsgraph=None):
    """An undo while flying (Ctrl+Z, the Edit menu) lands the drone first. It puts other data in the place of the
    file's, and the flight holds on to what was there: until 25 December 2026 a recorded one went on to write into its
    freed keyframes, which crashed Blender. Landed, the flight is an undo step (ER_OT_Fly.land()), and one more is made
    after it for the undo to take back: so Ctrl+Z in flight lands and loses nothing, and the next one takes back the
    flight."""
    if _flying is not None:
        _flying.land(bpy.context)
        bpy.ops.ed.undo_push(message="Land")


@bpy.app.handlers.persistent
def land_before_redo(_scene, _depsgraph=None):
    """A redo while flying lands the drone likewise. The flight's step is the newest then, with nothing after it to
    redo."""
    if _flying is not None:
        _flying.land(bpy.context)


def is_drone(obj):
    """A Drone this add-on built: its mesh is the drone's (rig.MESH_NAME)"""
    return obj.type == 'MESH' and obj.name.startswith("Drone") and obj.data.name.startswith(rig.MESH_NAME)


def is_drone_camera(obj):
    return obj.type == 'CAMERA' and obj.name.startswith("Drone_Camera") and obj.data.name.startswith("Drone_Camera")


def replace_drones(drone, camera):
    """Delete every earlier drone in the file, with its camera and their data, the new ones in their place wherever the
    file has them: in the drivers that keep a map's levels in their order and its sky and fog with the lens clip, in
    constraints and as parents. (Deleted alone, until 25 December 2026, they left those drivers without a camera, which
    Blender then doesn't run: the levels no longer followed the drone, and the file was saved so.)"""
    for obj in [obj for obj in bpy.data.objects if is_drone(obj) or is_drone_camera(obj)]:
        new = camera if obj.type == 'CAMERA' else drone
        if obj != new:
            obj.data.user_remap(new.data)
            obj.user_remap(new)
            bpy.data.objects.remove(obj, do_unlink=True)
    # Their data, and any left over without an object
    for mesh in [mesh for mesh in bpy.data.meshes if mesh.name.startswith(rig.MESH_NAME) and mesh != drone.data]:
        bpy.data.meshes.remove(mesh, do_unlink=True)
    for data in [data for data in bpy.data.cameras if data.name.startswith("Drone_Camera") and data != camera.data]:
        bpy.data.cameras.remove(data, do_unlink=True)
    # (the names they're found by, taken until now)
    drone.name, drone.data.name = "Drone", rig.MESH_NAME
    camera.name = camera.data.name = "Drone_Camera"
    # The last flight's are gone too
    flight.drone_obj = flight.drone_camera = None


class ER_OT_AddToScene(bpy.types.Operator):
    """Give the scene a new drone and drone camera, in place of any it had. The camera is the scene's too if it has none,
    as after its old drone is deleted"""
    bl_idname = "er.add_to_scene"
    bl_label = "Add Drone to Scene"

    def execute(self, context):
        scene = context.scene
        # The HUD's render objects, remade below
        hud_render.remove(scene)

        drone_rig = scene.drone_rig
        drone = rig.build_drone(scene)
        camera = rig.build_camera(scene, drone, scene.control_settings.default_clip_start)
        replace_drones(drone, camera)
        drone_rig.drone, drone_rig.camera = drone, camera
        if scene.camera is None:
            scene.camera = drone_rig.camera

        hud_render.update(scene)

        for obj in context.selected_objects:
            obj.select_set(False)
        drone.select_set(True)
        context.view_layer.objects.active = drone
        self.report({'INFO'}, "Drone added to the scene.")
        return {'FINISHED'}


class ER_OT_BakeAnimation(bpy.types.Operator):
    """Bake the drone camera's flight into an ordinary camera with editable location and rotation keyframes"""
    bl_idname = "er.bake_animation"
    bl_label = "Bake Animation"

    start_frame: bpy.props.IntProperty(name="Start Frame", description="The first frame to bake", default=1, min=1)
    end_frame: bpy.props.IntProperty(name="End Frame", description="The last frame to bake", default=250, min=1)

    def invoke(self, context, event):
        # The drone's recording's frames, else the last flight's
        drone_obj = context.scene.drone_rig.drone
        take = physics.Recording.of(drone_obj) if drone_obj and physics.available() else None
        if take is not None:
            self.start_frame, self.end_frame = take.start_frame, take.end_frame()
        else:
            self.start_frame, self.end_frame = flight.record_start_frame, flight.record_end_frame
        return context.window_manager.invoke_props_dialog(self)

    def execute(self, context):
        scene = context.scene
        drone_camera = scene.drone_rig.camera
        if drone_camera is None:
            self.report({'ERROR'}, "No Drone Camera detected. Click Add Drone first")
            return {'CANCELLED'}

        # A camera following the drone camera, baked into keyframes with its constraints cleared
        camera_data = bpy.data.cameras.new(BAKED_CAMERA)
        camera_data.lens = drone_camera.data.lens
        camera_data.clip_start = drone_camera.data.clip_start
        camera_data.clip_end = drone_camera.data.clip_end
        camera = bpy.data.objects.new(BAKED_CAMERA, camera_data)
        (context.collection or scene.collection).objects.link(camera)
        for kind in ('COPY_LOCATION', 'COPY_ROTATION'):
            constraint = camera.constraints.new(kind)
            constraint.target = drone_camera

        for obj in context.selected_objects:
            obj.select_set(False)
        camera.select_set(True)
        context.view_layer.objects.active = camera
        context.view_layer.update()

        # Each frame of the range replays the recording (physics.py's frame handler) as the bake steps through it
        bpy.ops.nla.bake(frame_start=self.start_frame, frame_end=self.end_frame, only_selected=True,
                         visual_keying=True, clear_constraints=True, bake_types={'OBJECT'},
                         channel_types={'LOCATION', 'ROTATION'})
        # In the world as far moved as the recording had it on each frame (world_origin.py)
        moved = world_origin.offset_curves(scene.drone_rig.drone)
        if moved is not None:
            world_origin.key_offsets(camera, {frame: [curve.evaluate(frame) for curve in moved]
                                              for frame in range(self.start_frame, self.end_frame + 1)})
        self.report({'INFO'}, f"Baked frames {self.start_frame}-{self.end_frame} into {camera.name}: its location and "
                              f"rotation keys can be edited in the Graph Editor.")
        return {'FINISHED'}


def copy_settings(source, target):
    """Copy every add-on-defined setting of a settings group onto another of the same class: its own and its mixins'
    (control_settings' scaling settings), not Blender's own"""
    for prop in source.bl_rna.properties:
        name = prop.identifier
        if name in ("rna_type", "name") or prop.is_readonly or prop.type in ('POINTER', 'COLLECTION'):
            continue
        value = getattr(source, name)
        if getattr(prop, "array_length", 0) > 0:
            value = tuple(value)
        setattr(target, name, value)


def preferences(context):
    return context.preferences.addons[__package__].preferences


class ER_OT_StoreControls(bpy.types.Operator):
    """Keep the scene's controls settings in the add-on preferences, for Load Controls to give other scenes"""
    bl_idname = "er.store_controls"
    bl_label = "Store Controls"

    def execute(self, context):
        stored = preferences(context)
        for name in STORED_GROUPS:
            copy_settings(getattr(context.scene, name), getattr(stored, name))
        self.report({'INFO'}, "The controls' settings are kept in the preferences.")
        return {'FINISHED'}


class ER_OT_LoadControls(bpy.types.Operator):
    """Give the scene the controls settings Store Controls kept in the add-on preferences"""
    bl_idname = "er.load_controls"
    bl_label = "Load Controls"

    def execute(self, context):
        stored = preferences(context)
        for name in STORED_GROUPS:
            copy_settings(getattr(stored, name), getattr(context.scene, name))
        self.report({'INFO'}, "The scene has the controls' settings from the preferences.")
        return {'FINISHED'}


OPERATORS = (ER_OT_Fly, ER_OT_AddToScene, ER_OT_BakeAnimation, ER_OT_StoreControls, ER_OT_LoadControls)

HANDLERS = (("undo_pre", land_before_undo), ("redo_pre", land_before_redo))


def register():
    for handlers, handler in HANDLERS:
        if handler not in getattr(bpy.app.handlers, handlers):
            getattr(bpy.app.handlers, handlers).append(handler)


def unregister():
    for handlers, handler in HANDLERS:
        if handler in getattr(bpy.app.handlers, handlers):
            getattr(bpy.app.handlers, handlers).remove(handler)
