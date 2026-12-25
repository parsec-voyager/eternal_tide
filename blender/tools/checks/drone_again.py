"""Add Drone on a map that has one: does what followed the old drone's camera follow the new one's? 10 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/drone_again.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). A tiled
torus, whose floor and levels are scaled about the drone camera by drivers, and an empty that follows the camera and
grows with its clip end, as a map's Solid sky does. Each is held to where the camera in the scene puts it, the drone
moved: with the first drone; after Add Drone; after the drone was deleted by hand and Add Drone, when a flight's start
puts the map right (as it does a file saved broken); and after a flight that ended before Add Drone, a new map made.
Until 25 December 2026 Add Drone deleted the camera those drivers read, Blender stopped running them, and the file was
saved so.
Prints a DRONE AGAIN line a case, then DRONE AGAIN PASS; an assertion fails otherwise."""
import sys

import bpy
from mathutils import Vector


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


def placed(obj):
    return obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world


def check(case, map_obj, follower=None):
    """The drone moved, everything where its camera puts it"""
    drone, camera = bpy.context.scene.drone_rig.drone, bpy.context.scene.drone_rig.camera
    assert (drone.name, camera.name) == ("Drone", "Drone_Camera"), f"{case}: {drone.name} and {camera.name}"
    assert sum(obj.type == 'CAMERA' and obj.name.startswith("Drone_Camera") for obj in bpy.data.objects) == 1, case
    drone.location = Vector((5.0, -40.0, 12.0))
    bpy.context.view_layer.update()
    eye, middle = placed(camera).translation, placed(map_obj).translation
    pushed = [obj for obj in map_obj.children if "sub_push" in obj]
    assert len(pushed) > 1 and max(obj["sub_push"] for obj in pushed) > 0.0, f"{case}: {len(pushed)} levels"
    worst = 0.0
    for obj in pushed:
        push, place = obj["sub_push"], Vector((obj["sub_bx"], obj["sub_by"], obj["sub_bz"]))
        worst = max(worst, (placed(obj).translation - (middle + (1 + push) * place - push * (eye - middle))).length)
        assert all(curve.driver.is_valid for curve in obj.animation_data.drivers), f"{case}: {obj.name}'s drivers off"
    print(f"DRONE AGAIN {case}: {len(pushed)} levels, {worst:.1e} off")
    assert worst < 1e-4, f"{case}: a level {worst} off"
    if follower is not None:
        there = placed(follower)
        assert (there.translation - eye).length < 1e-4, f"{case}: the sky doesn't follow"
        assert abs(there.to_scale().x / camera.data.clip_end - 1) < 1e-5, f"{case}: the sky doesn't grow"


surface, flight = module("surface"), module("flight")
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
check("after a flight, Add Drone, another map", tiled("Other", 20.0))
print("DRONE AGAIN PASS")
