"""A surface map exported for the Rust engine's own host (Godot): one JSON file with what the engine's floor needs
and never changes while flying (the add-on's map_data.py, with all the engine works out of it written out), and what the
host draws and flies it with: the colors, the sky, the
scaling configs, and where the drone's camera starts (map units).
- A map made of copies of itself (a tree: copies_design.py says how one's designed), written as <name>.copies.json: its
  rules, read from the kinds' own objects and empties (the preview is never exported), told from its home piece's axes
  (copies_of()).
- A solid fractal (the add-on's copies.py: the Sierpinski tetrahedron, the Cantor cubes), a .copies.json too: the map
  its object holds, where the drone is in it (fractal_of()).
    Blender -b <map.blend> --python tools/export_map.py -- <out.json> [<object name>]
Without a name, the first surface map object in the file (a cells map's before a rule's), or in a file with none, its
first solid fractal, or its first home piece. The add-on's modules are imported from the repo this file is in (its
eternal_return/), or from the folder $ETERNAL_RETURN names.
"""

import importlib
import json
import os
import sys
import types

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import copies_design  # noqa: E402
import export_common  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PACKAGE = "eternal_return"
# Auto scale's Max Distance, in the scene's settings and in a scaling config's "auto_scale_config"
MAX_DISTANCE = "auto_scale_max_distance"


def floats(a):
    return [float(x) for x in np.asarray(a, dtype=np.float64).ravel()]


def size_of(obj):
    """How big a map is in the scene: the scene's units that one of its own is, its object's scale. SystemExit for one
    that's stretched or mirrored: a map file has the map as it is in its own axes, at one size"""
    size, mirrored = copies_design.size_of(np.array(obj.matrix_world, dtype=np.float64)[:3, :3])
    if size is None or mirrored:
        what = "mirrored" if size else "stretched or skewed"
        raise SystemExit(f"{obj.name}: not exported: it's {what} by its Scale, which a map in the game can't be. Give "
                         "it one Scale over 0 for all three axes. (To stretch or mirror a tiled map, do that to the "
                         "object it's made from, and tile it after)")
    # (a turned object's axes are off by a float32's last digit: one that isn't scaled is 1)
    return float(f"{size:.6g}")


def flown_from(obj, camera):
    """What the host flies any map with: the drone's camera where it starts (map units), the sky, the scaling configs in
    flight (the map's own, applied again when a click selects it, and the scene's default), the scene's settings with
    the map selected (it's what's flown: its scaling config applied first, as the add-on does on a click) and the rig.
    The host has the map in its own units, so what's in the scene's is written in the map's: how big the drone is, the
    meters a unit is and auto scale's Max Distance. (Its loops are a map's own, not the scale's limits, and it isn't
    wrapped.) Until 25 December 2026 a map scaled by 2 after it was tiled was flown by a drone twice too big for it."""
    size = size_of(obj)
    export_common.apply_scaling_config(obj)
    out = {
        "camera": None if camera is None else floats(camera),
        "sky": export_common.sky(obj.matrix_world),
        "config": export_common.config_json(obj.get("scaling_config")),
        "configs": export_common.configs(obj.matrix_world),
        "scene": export_common.scene_settings(),
        "rig": export_common.rig(obj.matrix_world),
    }
    out["rig"]["drone_scale"] /= size
    out["scene"]["unit_scale"] *= size
    configs = [config.get("auto_scale_config") for config in (out["config"], out["configs"]["default"]) if config]
    for settings in [out["scene"]["control_settings"], *configs]:
        distance = settings.get(MAX_DISTANCE) if isinstance(settings, dict) else None
        if isinstance(distance, (int, float)):
            settings[MAX_DISTANCE] = distance / size
    return out


def fractal_of(obj, copies):
    """A solid fractal's map (see the module's docstring): what the host's ErCopies flies and draws"""
    camera_obj = export_common.start_camera()
    if camera_obj is None:
        raise SystemExit(f"{obj.name}: no camera in the scene, so no place to start from")
    data = json.loads(copies.map_of(obj).file(obj[copies.STATE]))
    data.update(name=obj.name, **flown_from(obj, copies.map_point(obj, camera_obj.matrix_world.translation)))
    # (it has no biggest piece, so the game's drone may grow past its start: as the engine reads the maps' older files,
    # crates/engine/src/copies/digits.rs)
    data["scene"]["control_settings"]["auto_scale_max_at_start"] = False
    copies_design.check(obj.name, data)
    return data


def copies_of(home):
    """A map made of copies of itself (see the module's docstring): what the host's ErCopies flies and draws, the drone's
    camera where it starts (the home piece's units, in its axes)"""
    camera_obj = bpy.context.scene.camera or bpy.data.objects.get("Drone_Camera")
    if camera_obj is None:
        raise SystemExit(f"{home.name}: no camera in the scene, so no place to start from")
    rules = copies_design.rules_of(home)
    data = {
        "format": 1,
        "kind": "copies",
        "name": home.name,
        "rules": rules,
        # The map's origin is the home piece's, and its unit the piece's
        "center": ["0", "0", "0"],
        "unit": 1.0,
        **flown_from(home, home.matrix_world.inverted() @ camera_obj.matrix_world.translation),
    }
    copies_design.check(home.name, data)
    control = data["scene"].get("control_settings", {})
    if rules["endless"] and control.get("auto_scale_max_at_start"):
        print(f"EXPORT {home.name}: endless, and Max Distance From the Start is on: the drone grows no bigger than it "
              "starts, so it can't climb out")
    return data


def main():
    arguments = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = arguments[0]
    name = arguments[1] if len(arguments) > 1 else None
    package = types.ModuleType(PACKAGE)
    package.__path__ = [os.environ.get("ETERNAL_RETURN", os.path.join(REPO, PACKAGE))]
    sys.modules[PACKAGE] = package
    surface = importlib.import_module(PACKAGE + ".surface")
    copies = importlib.import_module(PACKAGE + ".copies")
    # (a file from before 24 December 2026 has its solid fractals in another form: read as this one, in memory only)
    copies.adopt_all()
    named = bpy.data.objects.get(name) if name is not None else None
    surfaces = [o for o in bpy.data.objects if o.get(surface.PROPERTY) is not None]
    homes = copies_design.homes()
    fractals = [o for o in bpy.data.objects if copies.is_copies(o)]
    solid = copies.is_copies(named) or (name is None and not surfaces and bool(fractals))
    if solid or (named is not None and copies_design.is_home(named)) or (name is None and not surfaces and homes):
        data = fractal_of(named or fractals[0], copies) if solid else copies_of(named or homes[0])
        if not out.endswith(".copies.json"):
            print(f"EXPORT {data['name']}: a map of copies is told by its name's .copies.json (main.gd), not {out}")
        with open(out, "w") as f:
            json.dump(data, f)
        kinds = data["rules"]["kinds"]
        print(f"EXPORT {data['name']}: {len(kinds)} kinds ({', '.join(kinds)}), "
              f"{sum(len(kind['copies']) for kind in kinds.values())} copies, "
              f"{sum(len(kind.get('solids', ())) for kind in kinds.values())} solids, "
              f"{'endless' if data['rules']['endless'] else 'the home piece the biggest'}, seed {data['rules']['seed']}, "
              f"{os.path.getsize(out)} bytes")
        return
    ss = importlib.import_module(PACKAGE + ".surface_substitution")
    map_data = importlib.import_module(PACKAGE + ".map_data")
    if name is None:
        if not surfaces:
            raise SystemExit("EXPORT: no surface map or solid fractal in this file (export_scene.py takes a scene of "
                             "plain objects, export_earth.py an Earth map)")
        name = min(surfaces, key=surface.is_substitution).name
    obj = bpy.data.objects[name]
    try:
        given = json.loads(map_data.whole(obj))
    except ValueError as error:
        # (a rhomb rule, Penrose's, on a triangle or mixed mesh, say: it's drawn on quads only)
        raise SystemExit(f"{name}: the engine has no such map: {error}")
    floor_color, outline_color, share, palette, paints = ss.colors_of(obj)
    camera_obj = export_common.start_camera()
    camera = surface.map_point(obj, camera_obj.matrix_world.translation) if camera_obj is not None else None
    data = {
        **given,
        "name": name,
        "colors": {"floor": floats(floor_color), "outline": floats(outline_color), "share": float(share),
                   "palette": [floats(c) for c in palette],
                   "paints": None if paints is None else [None if p is None else [floats(c) for c in p] for p in paints]},
        **flown_from(obj, camera),
    }
    with open(out, "w") as f:
        json.dump(data, f)
    kind = f"rule {given['rule']['name']}" if given["format"] == 2 else "cells"
    world = given["world"]
    print(f"EXPORT {name}: {kind}, {len(given['mesh']['corners'])} faces, world {world['text']}, k {world['k']}, "
          f"{os.path.getsize(out)} bytes")


main()
