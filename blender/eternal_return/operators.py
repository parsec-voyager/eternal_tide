"""The add-on's operators: Fly (the modal loop around flight.FlightFeatures), Add Drone, Bake Animation and
Store/Load Controls, with the drone rig and flight options settings groups and the add-on preferences Store Controls
keeps the controls' settings in."""
import traceback

import bpy
from bpy_extras import anim_utils

from . import airborne
from . import controls
from . import flight
from . import hud_render
from . import physics
from . import rig
from . import sound
from . import takes
from . import world_origin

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

    # The flight it flies, which owns all that's set up for it (airborne.Flight)
    _flight = None

    def read_controls(self):
        """The controller's axes, and each control's raw value from them. Through the controls module, so the flight
        harness's virtual controller (tools/flight_sim.py replaces controls.read_axes) takes effect."""
        axes = controls.read_axes(self._flight.controller)
        return controls.map_controls(axes, bpy.context.scene), axes

    def update_sound(self, context):
        """The drone's sound follows the throttle: its thrust as a fraction of the Maximum Thrust"""
        power = context.scene.control_settings.max_thrust
        throttle = abs(flight.dict_controls.get("throttle", 0.0)) / power if power > 0.0 else 0.0
        self._flight.sound.update(throttle)

    def execute(self, context):
        # The panel's button toggles
        if airborne.current is not None:
            airborne.current.land()
            return {'CANCELLED'}
        self._flight = airborne.Flight(self, context)
        return {'RUNNING_MODAL'} if self._flight.take_off(context) else {'CANCELLED'}

    def modal(self, context, event):
        # Landed by the button, or by an undo (airborne.land_before_undo())
        if airborne.current is not self._flight:
            return {'CANCELLED', 'PASS_THROUGH'}
        # (pressed anew: what's canceled with Esc in flight, a move or a menu, leaves its repeats and its release to the
        # flight, which landed the drone too until 27 December 2026)
        if event.type == 'ESC' and event.value == 'PRESS' and not event.is_repeat:
            self._flight.land()
            return {'CANCELLED'}

        if event.type == 'TIMER':
            try:
                self.tick(context)
            except Exception:
                # An exception escaping modal() would end the operator with the flight still set up
                traceback.print_exc()
                self._flight.land("The drone stopped after an error. See the system console for details.")
                return {'CANCELLED'}

        # The pilot can still use Blender while flying
        return {'PASS_THROUGH'}

    def cancel(self, context):
        """Blender ends the operator, as a file loads or it quits"""
        self._flight.land(undo_step=False)


def replace_drones(scene, drone, camera):
    """Delete every earlier drone but the other scenes' own, with its camera and their data, the new ones in their place
    wherever the file has them: in the drivers that keep a map's levels in their order and its sky and fog with the lens
    clip, in constraints and as parents. (Deleted alone, until 25 December 2026, they left those drivers without a
    camera, which Blender then doesn't run: the levels no longer followed the drone, and the file was saved so.) What was
    recorded on them stays in the file. (Until 27 December 2026 it didn't, and the other scenes were given this one's
    new drone, tilted by its Camera Tilt.)"""
    # (one that's in this scene too, in a linked copy, is replaced in both)
    kept = {obj for other in bpy.data.scenes for obj in rig.own_drone(other)} - set(rig.own_drone(scene))
    named = scene.drone_rig.drone, scene.drone_rig.camera
    for obj in [obj for obj in bpy.data.objects if obj in named or rig.is_drone(obj) or rig.is_drone_camera(obj)]:
        new = camera if obj.type == 'CAMERA' else drone
        if obj == new or obj in kept:
            continue
        physics.put_aside_recording(obj)
        if all(obj.data != other.data for other in kept):
            obj.data.user_remap(new.data)
        obj.user_remap(new)
        bpy.data.objects.remove(obj, do_unlink=True)
    # Their data, and any left over without an object
    kept_data = {obj.data for obj in (drone, camera, *kept)}
    for mesh in [mesh for mesh in bpy.data.meshes if mesh.name.startswith(rig.MESH_NAME) and mesh not in kept_data]:
        bpy.data.meshes.remove(mesh, do_unlink=True)
    for data in [data for data in bpy.data.cameras if data.name.startswith("Drone_Camera") and data not in kept_data]:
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
    # (An undo step of its own, and the last operation there is to adjust: one before it, run again, would take the
    # drone with it)
    bl_options = {'REGISTER', 'UNDO'}

    def execute(self, context):
        scene = context.scene
        # The HUD's render objects, remade below
        hud_render.remove(scene)

        drone_rig = scene.drone_rig
        drone = rig.build_drone(scene)
        camera = rig.build_camera(scene, drone, scene.control_settings.default_clip_start)
        replace_drones(scene, drone, camera)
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
    bl_options = {'REGISTER', 'UNDO'}

    start_frame: bpy.props.IntProperty(name="Start Frame", description="The first frame to bake", default=1, min=1)
    end_frame: bpy.props.IntProperty(name="End Frame", description="The last frame to bake", default=250, min=1)

    def invoke(self, context, event):
        # The drone's recording's frames, else the last flight's
        drone_obj = context.scene.drone_rig.drone
        take = physics.Recording.of(drone_obj) if drone_obj and physics.available() else None
        if take is not None:
            self.start_frame, self.end_frame = take.start_frame, take.end_frame()
        else:
            self.start_frame, self.end_frame = airborne.last_frames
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
        self.bake_lens_clip(scene, camera)
        self.report({'INFO'}, f"Baked frames {self.start_frame}-{self.end_frame} into {camera.name}: its location and "
                              f"rotation keys can be edited in the Graph Editor.")
        return {'FINISHED'}


    def bake_lens_clip(self, scene, camera):
        """The lens clip of the recorded flight on each frame, keyed on the baked camera's data, in the action its place
        is baked into"""
        take = physics.Recording.of(scene.drone_rig.drone) if scene.drone_rig.drone and physics.available() else None
        curves = take.clip_curves() if take is not None else None
        if curves is None:
            return
        track = takes.Track()
        for data_path, curve in zip(("clip_start", "clip_end"), curves):
            for frame in range(self.start_frame, self.end_frame + 1):
                track.key(data_path, 0, frame, curve.evaluate(frame), "Lens Clip")
        action = camera.animation_data.action
        slot = action.slots.new('CAMERA', camera.data.name)
        track.write(anim_utils.action_ensure_channelbag_for_slot(action, slot).fcurves)
        animation = camera.data.animation_data_create()
        animation.action, animation.action_slot = action, slot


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
