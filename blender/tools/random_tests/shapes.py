"""Random shapes tiled (Tile Selected Object): any of Blender's own, of any size and turn, stretched or mirrored, some
two joined, with modifiers or without, tiled in any way the panel has (seeds.py says how to run it). A shape is tiled or
refused in words, and nothing is left behind by a refusal, nor by Remove Map. The map settles around a drone put here and
there, and its heights are finite. exports.py makes its objects by this file's any_shape() too."""
import math
import os
import sys
import time

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seeds  # noqa: E402
import hand_flown  # noqa: E402
from seeds import select  # noqa: E402

designs, map_objects, parts, surface = (hand_flown.module(name) for name in
                                        ("designs", "map_objects", "parts", "surface"))
# Seconds that tiling may take (30 at the most on 4 busy cores, for QuadriFlow's tries of a monkey with few faces)
SLOW = 150.0

add, objects = bpy.ops.mesh, bpy.ops.object
SHAPES = {
    "cube": lambda r: add.primitive_cube_add(size=r.uniform(0.1, 20.0)),
    "sphere": lambda r: add.primitive_uv_sphere_add(segments=r.randint(3, 40), ring_count=r.randint(3, 20),
                                                    radius=r.uniform(0.1, 10.0)),
    "icosphere": lambda r: add.primitive_ico_sphere_add(subdivisions=r.randint(1, 4), radius=r.uniform(0.1, 10.0)),
    "cylinder": lambda r: add.primitive_cylinder_add(vertices=r.randint(3, 40), depth=r.uniform(0.05, 10.0),
                                                     end_fill_type=r.choice(('NGON', 'TRIFAN', 'NOTHING'))),
    "cone": lambda r: add.primitive_cone_add(vertices=r.randint(3, 40), radius2=r.choice((0.0, 0.5)),
                                             end_fill_type=r.choice(('NGON', 'NOTHING'))),
    "torus": lambda r: add.primitive_torus_add(major_segments=r.randint(3, 48), minor_segments=r.randint(3, 16),
                                               major_radius=r.uniform(1.0, 5.0), minor_radius=r.uniform(0.1, 1.5)),
    "plane": lambda r: add.primitive_plane_add(size=r.uniform(0.5, 20.0)),
    "grid": lambda r: add.primitive_grid_add(x_subdivisions=r.randint(1, 12), y_subdivisions=r.randint(1, 12), size=8.0),
    "circle": lambda r: add.primitive_circle_add(vertices=r.randint(3, 16),
                                                 fill_type=r.choice(('NGON', 'TRIFAN', 'NOTHING'))),
    "monkey": lambda r: add.primitive_monkey_add(size=r.uniform(0.5, 5.0)),
    "text": lambda r: objects.text_add(),
    "curve": lambda r: bpy.ops.curve.primitive_bezier_circle_add(),
    "metaball": lambda r: objects.metaball_add(type=r.choice(('BALL', 'CUBE', 'CAPSULE'))),
}
MODIFIERS = {
    'BEVEL': lambda r, modifier: None, 'TRIANGULATE': lambda r, modifier: None, 'SUBSURF': lambda r, modifier: None,
    'WIREFRAME': lambda r, modifier: None, 'SIMPLE_DEFORM': lambda r, modifier: None,
    'MIRROR': lambda r, modifier: modifier.use_axis.__setitem__(r.randint(0, 2), True),
    'SOLIDIFY': lambda r, modifier: setattr(modifier, "thickness", r.uniform(0.01, 0.5)),
    'DECIMATE': lambda r, modifier: setattr(modifier, "ratio", r.uniform(0.2, 0.9)),
    'ARRAY': lambda r, modifier: (setattr(modifier, "count", r.randint(2, 3)),
                                  modifier.relative_offset_displace.__setitem__(0, r.choice((0.8, 1.0, 1.5)))),
}


def new_file():
    """A file with nothing but a drone"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()


def any_shape(r, twice=False, but=()):
    """A random shape with its modifiers, the active object: (it, what it is). twice: it may be two joined; but: none of
    these"""
    kind = r.choice([kind for kind in SHAPES if kind not in but])
    SHAPES[kind](r)
    obj = bpy.context.active_object
    if twice and obj.type == 'MESH' and r.random() < 0.25:
        SHAPES[kind](r)
        other = bpy.context.active_object
        other.location = (r.uniform(-2.0, 2.0),) * 3
        select(obj, other)
        bpy.ops.object.join()
        kind += " twice"
    if obj.type in ('FONT', 'CURVE'):
        obj.data.extrude, obj.data.bevel_depth = r.choice((0.0, 0.1)), r.choice((0.0, 0.05))
    elif obj.type == 'MESH':
        for name in r.choices(list(MODIFIERS), k=r.choice((0, 0, 1, 2))):
            MODIFIERS[name](r, obj.modifiers.new(name, name))
            kind += f" {name.lower()}"
    obj.rotation_euler = [r.uniform(-3.0, 3.0) for _ in range(3)]
    return obj, kind


def any_tiling(r):
    return {"layout_kind": r.choice(('QUADS', 'TRIANGLES', 'FACES')), "tiles": r.choice((50, 100, 300, 800)),
            "smooth": r.random() < 0.6, "merge": r.random() < 0.2, "frames": r.random() < 0.7,
            "floor": r.choice([floor[0] for floor in designs.FLOORS]), "factor": r.choice((2, 2, 3, 4, 5))}


def settled(r, obj, made):
    """The map settled around points near and far off it, and its height over them finite"""
    size = max(obj.dimensions) or 1.0
    for k in range(8):
        away = Vector([r.gauss(0.0, 1.0) for _ in range(3)]).normalized() * size * r.choice((0.3, 0.6, 1.0, 3.0))
        point = obj.matrix_world.translation + away
        bpy.context.view_layer.update()
        surface.settle(made, point, start=k == 0)
        parts.settle(made, point, budget=5.0, flying=k > 0)
        height = surface.surface_vector(made, point)
        if height is not None and not all(map(math.isfinite, height)):
            yield f"its height over {point[:]} is {height}"


def test(r, log):
    new_file()
    obj, kind = any_shape(r, twice=True)
    obj.location = [r.uniform(-50.0, 50.0) for _ in range(3)]
    size = r.choice((1.0, 1.0, r.uniform(0.01, 100.0)))
    obj.scale = [size * r.choice((1.0, 1.0, 1.0, -1.0, r.uniform(0.2, 3.0))) for _ in range(3)]
    how, name, before = any_tiling(r), obj.name, {obj.name for obj in bpy.data.objects}
    log += [kind, f"scaled by {[round(x, 3) for x in obj.scale]}", how]
    start, wrong = time.time(), []
    try:
        bpy.ops.er.tile_object('EXEC_DEFAULT', True, **how)
    except RuntimeError as refusal:
        # (what's reported as an error is raised here; an exception of the add-on's own comes with where it's from)
        log.append(f"refused: {str(refusal).strip()}")
        if "Traceback" in str(refusal):
            wrong.append("it ends in an error")
        obj = bpy.data.objects.get(name)
        if obj is None or obj.hide_get() or obj.hide_viewport:
            wrong.append("the refused object is hidden or gone")
    else:
        obj, made = bpy.data.objects[name], map_objects.map_of(bpy.context.active_object)
        wrong += settled(r, obj, made)
        select(made)
        bpy.ops.er.remove_map()
        if obj.hide_get():
            wrong.append("the object isn't shown again")
    if (took := time.time() - start) > SLOW:
        wrong.append(f"it took {took:.0f} s")
    if left := {obj.name for obj in bpy.data.objects} - before:
        wrong.append(f"left behind: {sorted(left)[:5]}")
    return wrong


if __name__ == "__main__":
    seeds.run("shapes", test)
