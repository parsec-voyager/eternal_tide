"""Random scenes and random tiled maps written for the game by export_scene.py and export_map.py (seeds.py says how to run
it): up to six of any shapes, some hidden, flat, parented, mirrored, tiny or huge; or one shape tiled in any way, the map
scaled or not. Each is written, as JSON, or refused in words."""
import contextlib
import io
import json
import os
import runpy
import sys
import tempfile

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seeds  # noqa: E402
import shapes  # noqa: E402

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def exported(tool, *args):
    """Why the tool refuses, None if it doesn't"""
    given, sys.argv = sys.argv, ["blender", "--", *args]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            runpy.run_path(os.path.join(TOOLS, tool), run_name="__main__")
    except SystemExit as refusal:
        return refusal.code if isinstance(refusal.code, str) else None
    finally:
        sys.argv = given


def written(folder):
    """The JSON files in a folder, each read"""
    for name in os.listdir(folder):
        if name.endswith(".json"):
            with open(os.path.join(folder, name)) as file:
                yield json.load(file)


def a_map(r, log):
    _obj, kind = shapes.any_shape(r)
    how = {**shapes.any_tiling(r), "tiles": r.choice((200, 500)), "merge": False}
    log += [kind, how]
    try:
        bpy.ops.er.tile_object('EXEC_DEFAULT', True, **how)
    except RuntimeError as refusal:
        log.append(f"not tiled: {str(refusal).strip()}")
        return None
    if r.random() < 0.5:
        bpy.context.active_object.scale = [r.choice((0.01, 0.5, 3.0, 100.0))] * 3
        log.append(f"scaled by {bpy.context.active_object.scale[0]:g}")
    return "export_map.py", "map.json"


def a_scene(r, log):
    made = []
    for _ in range(r.randint(1, 6)):
        # (metaballs melt into one another: Blender works on two of very unlike sizes for minutes)
        obj, kind = shapes.any_shape(r, but=["metaball"] if any(other.type == 'META' for other in made) else ())
        obj.location = [r.uniform(-20.0, 20.0) for _ in range(3)]
        obj.scale = [r.choice((1.0, 1.0, -1.0, 0.001, 50.0, r.uniform(0.2, 3.0))) for _ in range(3)]
        if made and r.random() < 0.4:
            obj.parent = r.choice(made)
        if r.random() < 0.1:
            obj.color = [r.random() for _ in range(4)]
        if r.random() < 0.1:
            obj.scale[2] = 0.0
        if r.random() < 0.15:
            obj.hide_set(True)
            kind += ", hidden"
        made.append(obj)
        log.append(kind)
    bpy.context.view_layer.objects.active = r.choice((*made, None))
    settings = bpy.context.scene.control_settings
    settings.auto_scale, settings.auto_scale_mesh = r.random() < 0.5, r.random() < 0.5
    return "export_scene.py", None


def test(r, log):
    shapes.new_file()
    what = r.choice((a_map, a_scene))(r, log)
    if what is None:
        return []
    bpy.context.view_layer.update()
    with tempfile.TemporaryDirectory() as folder:
        tool, name = what
        refused = exported(tool, os.path.join(folder, name)) if name else exported(tool, folder, "scene")
        if refused:
            log.append(f"refused: {refused}")
        elif not list(written(folder)):
            return [f"{tool} wrote nothing and didn't say why"]
    return []


seeds.run("exports", test)
