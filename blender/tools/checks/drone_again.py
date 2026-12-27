"""Add Drone on a map that has one: does what followed the old drone's camera follow the new one's? 10 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/drone_again.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). A tiled
torus, whose floor and levels are scaled about the drone camera by drivers, and an empty that follows the camera and
grows with its clip end, as a map's Solid sky does. Each is held to where the camera in the scene puts it, the drone
moved: with the first drone; after Add Drone; after the drone was deleted by hand and Add Drone, when a flight's start
puts the map right (as it does a file saved broken); and after a flight that ended before Add Drone, a new map made.
Until 25 December 2026 Add Drone deleted the camera those drivers read, Blender stopped running them, and the file was
saved so. Then Add Drone taken back by an undo, and in a file of several scenes: each has a drone of its own, tilted by
its own Camera Tilt and what its maps read (until 27 December 2026 all were given the drone added last), but for a
linked copy, whose objects are the first scene's too. A map turned and scaled by the user has its levels scaled about the
camera as well (until 27 December 2026 they stood beside its frames, or under its floor).
Prints a DRONE AGAIN line a case, then DRONE AGAIN PASS; an assertion fails otherwise."""
import math
import sys

import bpy
from mathutils import Matrix, Vector


def module(name):
    return next(found for key, found in sys.modules.items() if key.endswith("eternal_return." + name))


def tiled(name, x):
    """A torus at x, tiled"""
    bpy.ops.mesh.primitive_torus_add(major_radius=3, location=(x, 0.0, 0.0))
    bpy.context.object.name = name
    bpy.context.view_layer.update()
    bpy.ops.er.tile_object('EXEC_DEFAULT', tiles=200)
    return bpy.context.object


def sky():
    """An empty that follows the drone camera, and grows with its clip end"""
    camera = bpy.data.objects["Drone_Camera"]
    follower = bpy.data.objects.new("Sky", None)
    bpy.context.scene.collection.objects.link(follower)
    follower.constraints.new('COPY_LOCATION').target = camera
    driver = follower.driver_add("scale", 0).driver
    variable = driver.variables.new()
    variable.name = "c"
    variable.targets[0].id_type = 'CAMERA'
    variable.targets[0].id = camera.data
    variable.targets[0].data_path = "clip_end"
    driver.expression = "c"
    return follower


def older(map_obj):
    """The map's levels' drivers as they were made until 27 December 2026"""
    for obj in map_obj.children:
        for curve in obj.animation_data.drivers if "sub_push" in obj else ():
            if curve.data_path == "location":
                driver, axis = curve.driver, "xyz"[curve.array_index]
                for variable in list(driver.variables):
                    if variable.name not in ("p", "b", axis, "o" + axis):
                        driver.variables.remove(variable)
                driver.expression = f"(1 + p) * b - p * min(1e9, max(-1e9, {axis} - o{axis}))"


def placed(obj):
    return obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world


def check(case, map_obj, follower=None):
    """The drone moved, everything where its camera puts it"""
    scene = bpy.context.scene
    drone, camera = scene.drone_rig.drone, scene.drone_rig.camera
    assert (drone.name, camera.name) == ("Drone", "Drone_Camera"), f"{case}: {drone.name} and {camera.name}"
    assert sum(obj.type == 'CAMERA' and obj.name.startswith("Drone_Camera") for obj in scene.objects) == 1, case
    drone.location = Vector((5.0, -40.0, 12.0))
    bpy.context.view_layer.update()
    eye = placed(camera).translation
    pushed = [obj for obj in map_obj.children if "sub_push" in obj]
    assert len(pushed) > 1 and max(obj["sub_push"] for obj in pushed) > 0.0, f"{case}: {len(pushed)} levels"
    worst = 0.0
    for obj in pushed:
        push, place = obj["sub_push"], Vector((obj["sub_bx"], obj["sub_by"], obj["sub_bz"]))
        there = placed(map_obj) @ Matrix.LocRotScale(place, None, Vector.Fill(3, obj["sub_bs"]))
        there = Matrix.Translation(eye) @ Matrix.Scale(1 + push, 4) @ Matrix.Translation(-eye) @ there
        worst = max(worst, *((a - b).length for a, b in zip(placed(obj).col, there.col)))
        assert all(curve.driver.is_valid for curve in obj.animation_data.drivers), f"{case}: {obj.name}'s drivers off"
    print(f"DRONE AGAIN {case}: {len(pushed)} levels, {worst:.1e} off")
    assert worst < 1e-4, f"{case}: a level {worst} off"
    if follower is not None:
        there = placed(follower)
        assert (there.translation - eye).length < 1e-4, f"{case}: the sky doesn't follow"
        assert abs(there.to_scale().x / camera.data.clip_end - 1) < 1e-5, f"{case}: the sky doesn't grow"


def own_drones(scenes, tilts):
    """Each scene has a drone of its own, tilted as the scene says, and it's the one the maps read there"""
    drones = [(scene.drone_rig.drone, scene.drone_rig.camera) for scene in scenes]
    assert len({part for drone in drones for part in drone}) == 2 * len(scenes), f"shared drones: {drones}"
    for scene, tilt in zip(scenes, tilts):
        bpy.context.window.scene = scene
        scene.drone_physics.camera_tilt = tilt
    for scene, (drone, camera), tilt in zip(scenes, drones, tilts):
        bpy.context.window.scene = scene
        bpy.context.view_layer.update()
        assert [obj for obj in scene.objects if obj.type == 'CAMERA'] == [camera] and drone.name in scene.objects, scene
        assert rig.drone_camera() == scene.camera == camera and camera.parent == drone, scene.name
        turned = camera.evaluated_get(bpy.context.evaluated_depsgraph_get()).rotation_euler.x
        assert abs(turned - math.pi / 2 - tilt) < 1e-5, f"{scene.name}: tilted {turned - math.pi / 2}, not {tilt}"
        clip_end, camera.data.clip_end = camera.data.clip_end, 1000.0 * (1 + tilt)
        assert abs(sphere.drone_clip_end() - camera.data.clip_end) < 1e-3, f"{scene.name}: another's lens clip"
        camera.data.clip_end = clip_end
    print(f"DRONE AGAIN {len(scenes)} scenes: {', '.join(drone.name for drone, _camera in drones)}")


flight, rig, sphere, surface = (module(name) for name in ("flight", "rig", "sphere", "surface"))
for thing in list(bpy.data.objects):
    bpy.data.objects.remove(thing)
bpy.ops.er.add_to_scene()
bpy.data.objects["Drone"].location = (0.0, -10.0, 0.0)
torus = tiled("Torus", 0.0)
follower = sky()
check("the first drone", torus, follower)

bpy.ops.er.add_to_scene()
check("Add Drone again", torus, follower)

for thing in (bpy.data.objects["Drone_Camera"], bpy.data.objects["Drone"]):
    bpy.data.objects.remove(thing)
bpy.ops.er.add_to_scene()
surface.settle(torus, bpy.data.objects["Drone_Camera"].matrix_world.translation)
check("deleted by hand, Add Drone, a flight's start", torus)

flight.drone_obj, flight.drone_camera = bpy.data.objects["Drone"], bpy.data.objects["Drone_Camera"]
bpy.ops.er.add_to_scene()
turned = tiled("Other", 20.0)
check("after a flight, Add Drone, another map", turned)

# (a map that the user has turned and scaled, parented to something turned)
stand = bpy.data.objects.new("Stand", None)
bpy.context.scene.collection.objects.link(stand)
stand.rotation_euler, stand.scale = (0.4, -1.0, 0.2), (0.5, 0.5, 0.5)
turned.parent, turned.rotation_euler, turned.scale = stand, (math.pi, 0.3, 1.0), (3.0, 3.0, 3.0)
check("a map turned and scaled", turned)
older(turned)
bpy.data.objects["Drone"].location = placed(turned) @ Vector((3.0, -1.0, 2.0))
bpy.context.view_layer.update()
surface.settle(turned, bpy.data.objects["Drone_Camera"].matrix_world.translation)
check("an older map turned and scaled, a flight's start", turned)

bpy.data.objects["Drone"]["the first"] = True
name = torus.name
bpy.ops.ed.undo_push(message="A drone")
bpy.ops.er.add_to_scene('EXEC_DEFAULT', True)
assert "the first" not in bpy.data.objects["Drone"]
bpy.ops.ed.undo()
assert "the first" in bpy.data.objects["Drone"], "Add Drone isn't taken back"
torus = bpy.data.objects[name]
surface.settle(torus, bpy.data.objects["Drone_Camera"].matrix_world.translation)
check("Add Drone undone", torus)

# (the settings of another, with its drone's name in them, and none of its objects)
first = bpy.context.scene
follower = sky()
bpy.ops.scene.new(type='EMPTY')
settings = bpy.context.scene
bpy.context.window.scene = first
bpy.ops.er.add_to_scene()
check("Add Drone with a scene of the same settings", torus, follower)
bpy.ops.scene.new(type='LINK_COPY')
linked = bpy.context.scene
bpy.ops.er.add_to_scene()
assert linked.drone_rig.drone == first.drone_rig.drone and linked.drone_rig.drone.name in first.objects
check("Add Drone in a linked copy", torus, follower)
bpy.context.window.scene = first
bpy.data.scenes.remove(linked)
# (its Camera Tilt was the one read)
bpy.ops.er.add_to_scene()

bpy.context.window.scene = settings
bpy.ops.er.add_to_scene()
assert not bpy.ops.er.tile_object.poll(), "a second scene's drone can be tiled"
bpy.context.window.scene = first
bpy.ops.scene.new(type='FULL_COPY')
copy = bpy.context.scene
scenes, tilts = (first, settings, copy), (0.1, 0.2, 0.3)
own_drones(scenes, tilts)
kept = first.drone_rig.drone
for scene in (settings, copy):
    bpy.context.window.scene = scene
    bpy.ops.er.add_to_scene()
    own_drones(scenes, tilts)
assert first.drone_rig.drone == kept and sum(obj.name.startswith("Drone") for obj in bpy.data.objects) == 6
bpy.context.window.scene = first
bpy.context.view_layer.update()
surface.settle(torus, first.drone_rig.camera.matrix_world.translation)
check("the first scene's map after them", torus)
print("DRONE AGAIN PASS")
