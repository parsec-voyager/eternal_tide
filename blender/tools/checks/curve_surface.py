"""Curves, texts, NURBS surfaces and metaballs measured to their surface, as the same shapes converted to meshes are
(and as the game measures them, whose maps have them as meshes). 5 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/curve_surface.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). Until 25
December 2026 they were measured to their origin, To Surface on or not. Each of a tube, one stretched unevenly, one with
a modifier, a flat disc, a curve with no thickness (its line), a text, a sphere of NURBS and a metaball, against its
copy converted to a mesh:
- what the core is told from places all round it: the nearest point, and a step through its surface (stop at surface);
- the horizon's down with Horizon Surface, and auto scale's distance with Auto Scale Surface;
- flown at by the real Fly operator (hand_flown.py), auto scale and Tidal Lock to the surface, Gravity toward it, and
  stop at surface on: the same flight, frame by frame, and another one than with the three to the origin;
- two of them, the nearer taken by Select Nearest: the same flight too. (On 25 December 2026 it stopped there with an
  error: the selection had changed since Blender last worked the scene out, so it did that as the core measured the new
  one, in the middle of the core's step.)
Then an empty, which has no surface, is still measured to its origin, and so is a tube disabled in viewports; a tube
made thicker or bigger in flight is measured as it is then; and Select Nearest takes a tube, but passes over a curve
with no thickness.
Prints a CURVE SURFACE line a shape, then CURVE SURFACE PASS; an assertion fails otherwise."""
import os
import random
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402
from hand_flown import fly, land, module, shown  # noqa: E402

core_flight = module("core_flight")
SURFACES = ("auto_scale_mesh", "tidal_lock_mesh", "gravity_mesh")


def tube(radius=3.0):
    bpy.ops.curve.primitive_bezier_circle_add(radius=radius)
    bpy.context.object.data.bevel_depth = 0.5


def stretched():
    tube()
    bpy.context.object.scale = (1.0, 2.0, 0.5)
    bpy.context.object.rotation_euler = (0.3, 0.2, 0.1)


def smoothed():
    tube()
    bpy.context.object.modifiers.new("Smoother", 'SUBSURF')


def disc():
    bpy.ops.curve.primitive_bezier_circle_add(radius=3.0)
    bpy.context.object.data.dimensions, bpy.context.object.data.fill_mode = '2D', 'BOTH'


def line():
    bpy.ops.curve.primitive_bezier_circle_add(radius=3.0)


def text():
    bpy.ops.object.text_add()
    bpy.context.object.data.extrude = 0.2


def nurbs():
    bpy.ops.surface.primitive_nurbs_surface_sphere_add(radius=2.0)


def metaball():
    bpy.ops.object.metaball_add(radius=3.0)


def alone(make):
    """A new file with a drone and what make adds, selected, no gravity but the object's"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.data.objects.remove(bpy.data.objects["Cube"])
    bpy.ops.er.add_to_scene()
    settings = bpy.context.scene.control_settings
    settings.auto_scale = settings.tidal_lock = settings.stop_at_surface = settings.horizon = True
    settings.auto_scale_max_at_start = settings.auto_deselect = settings.keep_drone_at_origin = False
    bpy.context.scene.drone_physics.gravity = -2.0
    make()
    selected(bpy.context.object)
    return bpy.context.object


def selected(obj):
    for other in bpy.context.selected_objects:
        other.select_set(False)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.context.view_layer.update()


def converted(obj):
    """obj made a mesh, as Object > Convert does"""
    selected(obj)
    bpy.ops.object.convert(target='MESH')
    assert bpy.context.object.type == 'MESH'
    bpy.context.view_layer.update()
    return bpy.context.object


def told(obj):
    """What the core and the horizon are told of obj from places all round it, and of steps from one to the next"""
    flown, rng = core_flight.current.features, random.Random(1)
    around = core_flight.Surroundings(flown, obj)
    places = [tuple(rng.uniform(-6.0, 6.0) for _ in range(3)) for _ in range(200)]
    nearest = [around.measure(p)[1] for p in places]
    through = [around.crossing(a, b) for a, b in zip(places, places[1:])]
    down = flown.get_selected_object_direction(obj, bpy.context.scene.control_settings.horizon_mesh)
    return nearest, through, tuple(down), tuple(flown.get_selected_object_diff_vector(obj))


def off(ours, theirs):
    """How far apart two lists of points (or of distances, or Nones) are at the most"""
    assert [x is None for x in ours] == [x is None for x in theirs], "one is told of something, the other isn't"
    return max(((Vector(a) - Vector(b)).length for a, b in zip(ours, theirs) if a is not None), default=0.0)


def flight_at(obj, surface):
    """Where the camera is, frame by frame, flown at obj from 9 m off for two seconds, and how big the drone ends"""
    scene = bpy.context.scene
    for name in SURFACES + ("horizon_mesh",):
        setattr(scene.control_settings, name, surface)
    drone, camera = scene.drone_rig.drone, scene.drone_rig.camera
    drone.scale = (1.0, 1.0, 1.0)
    bpy.context.view_layer.update()
    drone.location += Vector((9.0, 0.5, 1.0)) - camera.matrix_world.translation
    selected(obj)
    fly(48)
    path = [tuple(place) for _frame, place in sorted(shown.items())]
    size = drone.matrix_world.median_scale
    return path, size


for make in (tube, stretched, smoothed, disc, line, text, nurbs, metaball):
    obj = alone(make)
    kind = obj.type
    ours, our_size = flight_at(obj, True)
    ours_told = told(obj)
    land()
    alone(make)
    theirs, their_size = flight_at(converted(bpy.context.object), True)
    theirs_told = told(bpy.context.object)
    land()
    far = off(ours, theirs), abs(our_size - their_size)
    nearest, through = off(ours_told[0], theirs_told[0]), off(ours_told[1], theirs_told[1])
    horizon, distance = off(ours_told[2:3], theirs_told[2:3]), off(ours_told[3:], theirs_told[3:])
    crossed = sum(step is not None for step in ours_told[1])
    to_origin, _size = flight_at(alone(make), False)
    land()
    other = off(ours, to_origin)
    print(f"CURVE SURFACE {make.__name__} ({kind.lower()}): the nearest points {nearest:.1e} apart, {crossed} steps "
          f"through it {through:.1e}; the flight {far[0]:.1e} apart, {other:.2f} from the one to the origin")
    assert max(nearest, through, horizon, distance, *far) < 1e-4, f"{make.__name__}: not as its mesh is"
    assert (crossed > 0) == (make is not line), f"{make.__name__}: {crossed} steps through it"
    assert other > 0.01, f"{make.__name__}: the same flight as to its origin"

# ----- the selection changed between two frames -----


def turns_at(make, mesh):
    """Where the camera is, frame by frame, as Select Nearest takes the nearer of two such things, the other selected"""
    first = alone(make)
    make()
    second = bpy.context.object
    # (metaballs named alike are one)
    second.name = "Second"
    if mesh:
        first, second = converted(first), converted(second)
    first.location, second.location = (0.0, 0.0, 0.0), (30.0, 0.0, 0.0)
    settings, drone = bpy.context.scene.control_settings, bpy.context.scene.drone_rig.drone
    settings.select_nearest = settings.auto_scale_mesh = True
    drone.location = (-9.0, 0.5, 1.0)
    selected(second)
    fly(12)
    assert core_flight.current.features.get_selected_object() == first
    path = [tuple(place) for _frame, place in sorted(shown.items())]
    land()
    return path


for make in (tube, text, nurbs, metaball):
    assert off(turns_at(make, False), turns_at(make, True)) < 1e-4, f"{make.__name__}: not taken as its mesh is"

# ----- what has no surface, and what changes -----

empty = alone(bpy.ops.object.empty_add)
flight_at(empty, True)
features = core_flight.current.features
assert core_flight.Surroundings(features, empty).measure((5.0, 0.0, 0.0))[:2] == ((0.0, 0.0, 0.0), None)
assert features.get_closest_point_on_mesh(empty, Vector((5.0, 0.0, 0.0))) == Vector()
land()

ring = alone(tube)
flight_at(ring, True)
features = core_flight.current.features
for radius, thickness in ((3.0, 0.5), (3.0, 1.0), (4.5, 1.0)):
    ring.data.bevel_depth, ring.scale = thickness, (radius / 3.0,) * 3
    bpy.context.view_layer.update()
    near = features.get_closest_point_on_mesh(ring, Vector((20.0, 0.0, 0.0)))
    edge = radius * (1.0 + thickness / 3.0)
    assert abs(near.x - edge) < 1e-3, f"a tube of radius {radius}, {thickness} thick, is told to end at {near.x}"
ring.hide_viewport = True
bpy.context.view_layer.update()
assert features.get_closest_point_on_mesh(ring, Vector((20.0, 0.0, 0.0))) == Vector(), "a disabled tube"
land()

# An object scaled unevenly, which has a tree of the add-on's own: animated by a modifier, and beside another
ball = alone(bpy.ops.mesh.primitive_uv_sphere_add)
flight_at(ball, True)
features, trees = core_flight.current.features, []
swell = ball.modifiers.new("Swell", 'DISPLACE')
swell.mid_level, ball.scale = 0.0, (2.0, 1.0, 1.0)
for strength in (0.0, 1.0, 0.0):
    swell.strength = strength
    bpy.context.view_layer.update()
    near = features.get_closest_point_on_mesh(ball, Vector((20.0, 0.0, 0.0)))
    assert abs(near.x - 2.0 - 2.0 * strength) < 1e-3, f"a ball swollen by {strength} is told to end at {near.x}"
twin = ball.copy()
bpy.context.scene.collection.objects.link(twin)
twin.location.x = -10.0
bpy.context.view_layer.update()
for obj, end in 2 * ((ball, 2.0), (twin, -8.0)):
    near = features.get_closest_point_on_mesh(obj, Vector((20.0, 0.0, 0.0)))
    trees.append(features._world_bvhs[obj.session_uid][-1])
    assert abs(near.x - end) < 1e-3, f"{obj.name} is told to end at {near.x}"
assert trees[:2] == trees[2:], "the trees of two objects in turn are built again at each look"
features.BVH_MOST = 1
features.get_closest_point_on_mesh(ball, Vector((20.0, 0.0, 0.0)))
assert list(features._world_bvhs) == [ball.session_uid], "every tree there was is kept"
del features.BVH_MOST
ball.modifiers.new("Smooth", 'SUBSURF')
ends = []
for mode in ('OBJECT', 'EDIT', 'OBJECT'):
    bpy.ops.object.mode_set(mode=mode)
    bpy.context.view_layer.update()
    ends.append(features.get_closest_point_on_mesh(ball, Vector((20.0, 0.0, 0.0))).x)
assert abs(ends[0] - 2.0) < 0.05 and max(ends) - min(ends) < 1e-5, f"in and out of Edit Mode a ball ends at {ends}"
bpy.data.objects.remove(twin)
land()

# ----- Select Nearest -----

path = alone(line)
path.name, path.location = "Path", (8.0, 0.0, 0.0)
tube()
bpy.context.object.name = "Tube"
bpy.ops.mesh.primitive_cube_add(location=(-12.0, 0.0, 0.0))
bpy.context.object.name = "Block"
bpy.context.scene.control_settings.select_nearest = True
flight_at(bpy.context.object, True)
name = core_flight.current.features.get_selected_object().name
land()
assert name == "Tube", f"Select Nearest took {name}"
print("CURVE SURFACE PASS")
