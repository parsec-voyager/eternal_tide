"""Random flights by the Fly operator itself, two dozen stretches a seed: any axis of the controller anywhere, any setting
of the panels to any value it takes, clicks, objects selected and deleted, undo in flight, landing and flying again, over
a map or two of random kinds or a plain object (seeds.py says how to run it). The flight goes on through all of it, it
says no error, and the drone and its lens stay finite."""
import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seeds  # noqa: E402
import hand_flown  # noqa: E402
from seeds import step  # noqa: E402

airborne, designs, flight = (hand_flown.module(name) for name in ("airborne", "designs", "flight"))
SETTINGS = "control_settings", "stick_rates", "flight_options", "drone_physics", "drone_hud"
AXES = 8
axes, said = [0.0] * 16, []
hand_flown.controls.read_axes = lambda _controller: list(axes)
land = airborne.Flight.land


def heard(self, error=None, *args, **kwargs):
    """A flight that lands for an error says it here"""
    if error:
        said.append(str(error))
    return land(self, error, *args, **kwargs)


def pick(_operator, context):
    """What a click selects, which Blender only tells in a window: what's in the middle of the camera's view"""
    camera = bpy.context.scene.drone_rig.camera
    ahead = camera.matrix_world.to_quaternion() @ Vector((0.0, 0.0, -1.0))
    hit, _at, _normal, _face, obj, _matrix = context.scene.ray_cast(
        context.evaluated_depsgraph_get(), camera.matrix_world.translation, ahead)
    bpy.ops.object.select_all(action='DESELECT')
    if hit and obj.original.name in context.view_layer.objects and not obj.original.hide_select:
        obj.original.select_set(True)
        context.view_layer.objects.active = obj.original


airborne.Flight.land, flight.FlightFeatures.select_center = heard, pick


def set_any(r):
    """Any setting of the panels, to its least, its most, its default or a value between"""
    name = r.choice(SETTINGS)
    group = getattr(bpy.context.scene, name)
    prop = r.choice([prop for prop in group.bl_rna.properties if prop.identifier not in ("rna_type", "name")
                     and not prop.is_readonly and prop.type in ('BOOLEAN', 'INT', 'FLOAT', 'ENUM')])
    size = getattr(prop, "array_length", 0)

    def value():
        if prop.type == 'BOOLEAN':
            return r.random() < 0.5
        if prop.type == 'ENUM':
            return r.choice([item.identifier for item in prop.enum_items])
        least, most = max(prop.soft_min, -1e4), min(prop.soft_max, 1e4)
        if prop.type == 'INT':
            return r.randint(int(least), int(most))
        return r.choice((least, most, r.uniform(least, most), 0.0 if size else prop.default))

    new = [value() for _ in range(size)] if size else value()
    setattr(group, prop.identifier, new)
    return f"{name}.{prop.identifier} = {new}"


def scene_of(r):
    """A plain sphere, a map or two, or nothing but the startup scene"""
    add = bpy.ops.mesh
    adds = {"torus": add.primitive_torus_add, "monkey": add.primitive_monkey_add, "cube": add.primitive_cube_add,
            "plane": add.primitive_plane_add, "sphere": add.primitive_uv_sphere_add}
    kind = r.choice(("nothing", "torus", "monkey", "cube", "two maps", "plane", "sphere"))
    for name in {"nothing": (), "two maps": ("torus", "cube")}.get(kind, (kind,)):
        adds[name](location=[r.uniform(-3.0, 3.0) for _ in range(3)])
        if name != "sphere":
            bpy.ops.er.tile_object('EXEC_DEFAULT', True, tiles=300, smooth=r.random() < 0.5,
                                   floor=r.choice([floor[0] for floor in designs.FLOORS]), frames=r.random() < 0.6,
                                   factor=r.choice((2, 3)))
    return kind


def finite():
    camera = bpy.data.objects["Drone_Camera"]
    values = [x for name in ("Drone", "Drone_Camera") for row in bpy.data.objects[name].matrix_world for x in row]
    assert all(map(math.isfinite, (*values, camera.data.lens, camera.data.clip_start, camera.data.clip_end))), \
        "the drone or its lens isn't finite"


def undo():
    bpy.ops.ed.undo()
    hand_flown.landed("an undo")
    hand_flown.fly(2)


def land_and_fly():
    hand_flown.land()
    hand_flown.fly(2)


def select_any(r):
    obj = r.choice([obj for obj in bpy.context.view_layer.objects if not obj.hide_viewport])
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    return f"select {obj.name}"


def delete_any(r):
    objects = [obj for obj in bpy.context.scene.objects if obj.name not in ("Drone", "Drone_Camera")]
    if not objects:
        return "nothing to delete"
    obj = r.choice(objects)
    name = obj.name
    bpy.data.objects.remove(obj)
    bpy.context.view_layer.update()
    return f"delete {name}"


def deselect(_r):
    bpy.ops.object.select_all(action='DESELECT')
    return "deselect"


# What's done between two stretches, and how often
DEEDS = ((0.35, set_any), (0.05, deselect), (0.05, select_any), (0.02, delete_any),
         (0.03, lambda _r: undo() or "undo in flight"), (0.04, lambda _r: land_and_fly() or "land and fly"),
         (0.46, lambda _r: None))


def flown(r, log):
    said.clear()
    axes[:] = [0.0] * 16
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    step("a drone")
    log.append(scene_of(r))
    # (two, for an undo in flight to leave the map)
    step("a scene")
    step("a scene, again")
    log += [set_any(r) for _ in range(r.choice((0, 3, 8)))]
    hand_flown.fly(3)
    for _ in range(r.choice((20, 40))):
        axes[:AXES] = [r.choice((0.0, 0.0, 1.0, -1.0, r.uniform(-1.0, 1.0))) for _ in range(AXES)]
        hand_flown.play(r.randint(1, 6))
        finite()
        chances, deeds = zip(*DEEDS)
        if done := r.choices(deeds, chances)[0](r):
            log.append(done)
        assert not bpy.ops.er.tile_object.poll(), "an object can be tiled in flight"
    hand_flown.land()


def test(r, log):
    try:
        flown(r, log)
    except Exception:
        if airborne.current is not None:
            land(airborne.current, undo_step=False)
        hand_flown.opened.clear()
        if said:
            log.append(f"the flight says {said[-1]}")
        raise
    return said


seeds.run("flights", test)
